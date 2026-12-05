//! CIF number allocation and short-lived reservations (DEB-2).
//!
//! Reservation rows under the high-water mark are reused smallest-first, and a
//! cancelled form returns its number to the pool instead of burning it. Every
//! mutation takes the same advisory lock so allocation stays serialized across
//! API instances.

use super::*;

pub const CIF_RESERVATION_TTL_MINUTES: i64 = 60;
const ALLOC_LOCK: &str = "debitur.cif.alloc";

#[derive(Debug, Serialize)]
pub struct CifReservation {
    pub cif: String,
    pub expires_at: DateTime<Utc>,
}

enum Candidate {
    Free(String),
    Next(String, i64),
}

async fn lock_alloc(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(ALLOC_LOCK)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

async fn reclaim_expired(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE debitur_cif_reservation
            SET status='FREE', reserved_by=NULL, expires_at=NULL
          WHERE status='RESERVED' AND expires_at <= now()",
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Picks the smallest usable number: a released reservation or the next value
/// past the high-water mark, whichever sorts first.
async fn pick_candidate(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
) -> Result<Option<Candidate>, sqlx::Error> {
    let free: Option<String> = sqlx::query_scalar(
        "SELECT cif FROM debitur_cif_reservation r
          WHERE status='FREE'
            AND NOT EXISTS (SELECT 1 FROM debitur d WHERE d.cif=r.cif)
          ORDER BY cif LIMIT 1",
    )
    .fetch_optional(&mut **tx)
    .await?;

    let next: Option<(String, i64)> = sqlx::query_as(
        "WITH RECURSIVE walk(n) AS (
             SELECT c.last_allocated + 1
               FROM debitur_cif_counter c
              WHERE c.id = 1 AND c.last_allocated < 9999999999999999
             UNION ALL
             SELECT w.n + 1
               FROM walk w
              WHERE w.n < 9999999999999999
                AND (EXISTS (SELECT 1 FROM debitur d
                              WHERE d.cif = lpad(w.n::text, 16, '0'))
                  OR EXISTS (SELECT 1 FROM debitur_cif_reservation r
                              WHERE r.cif = lpad(w.n::text, 16, '0')))
         )
         SELECT lpad(n::text, 16, '0') AS cif, n
           FROM walk
          WHERE NOT EXISTS (SELECT 1 FROM debitur d
                             WHERE d.cif = lpad(walk.n::text, 16, '0'))
            AND NOT EXISTS (SELECT 1 FROM debitur_cif_reservation r
                             WHERE r.cif = lpad(walk.n::text, 16, '0'))
          LIMIT 1",
    )
    .fetch_optional(&mut **tx)
    .await?;

    Ok(match (free, next) {
        (Some(f), Some((n_cif, n))) => Some(if f <= n_cif {
            Candidate::Free(f)
        } else {
            Candidate::Next(n_cif, n)
        }),
        (Some(f), None) => Some(Candidate::Free(f)),
        (None, Some((n_cif, n))) => Some(Candidate::Next(n_cif, n)),
        (None, None) => None,
    })
}

async fn reserve_locked(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: uuid::Uuid,
) -> ApiResult<CifReservation> {
    lock_alloc(tx).await?;
    reclaim_expired(tx).await?;
    match pick_candidate(tx).await? {
        None => Err(ApiError::conflict("Nomor CIF sudah habis.")),
        Some(Candidate::Free(cif)) => {
            let expires_at = sqlx::query_scalar::<_, DateTime<Utc>>(
                "UPDATE debitur_cif_reservation
                    SET status='RESERVED', reserved_by=$1,
                        expires_at = now() + make_interval(mins => $2::int)
                  WHERE cif=$3
                  RETURNING expires_at",
            )
            .bind(user_id)
            .bind(CIF_RESERVATION_TTL_MINUTES as i32)
            .bind(&cif)
            .fetch_one(&mut **tx)
            .await?;
            Ok(CifReservation { cif, expires_at })
        }
        Some(Candidate::Next(cif, n)) => {
            sqlx::query("UPDATE debitur_cif_counter SET last_allocated=$1 WHERE id=1")
                .bind(n)
                .execute(&mut **tx)
                .await?;
            let expires_at = sqlx::query_scalar::<_, DateTime<Utc>>(
                "INSERT INTO debitur_cif_reservation (cif, status, reserved_by, expires_at)
                 VALUES ($1, 'RESERVED', $2, now() + make_interval(mins => $3::int))
                 RETURNING expires_at",
            )
            .bind(&cif)
            .bind(user_id)
            .bind(CIF_RESERVATION_TTL_MINUTES as i32)
            .fetch_one(&mut **tx)
            .await?;
            Ok(CifReservation { cif, expires_at })
        }
    }
}

async fn consume_locked(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: uuid::Uuid,
    cif: &str,
) -> ApiResult<()> {
    lock_alloc(tx).await?;
    // Expiry is judged by the database clock so every API instance agrees with
    // `reclaim_expired` instead of comparing against its own wall clock.
    let row: Option<(String, Option<uuid::Uuid>, bool)> = sqlx::query_as(
        "SELECT status, reserved_by,
                (expires_at IS NULL OR expires_at <= now()) AS expired
           FROM debitur_cif_reservation WHERE cif=$1 FOR UPDATE",
    )
    .bind(cif)
    .fetch_optional(&mut **tx)
    .await?;

    match row {
        None => Err(ApiError::conflict("Nomor CIF tidak tersedia.").field("cif", "tidak tersedia")),
        Some((status, _, _)) if status == "FREE" => {
            Err(ApiError::conflict("Nomor CIF tidak tersedia.").field("cif", "tidak tersedia"))
        }
        Some((_, Some(owner), _)) if owner != user_id => {
            Err(ApiError::forbidden("CIF direservasi oleh pengguna lain.")
                .field("cif", "direservasi pengguna lain"))
        }
        Some((_, _, true)) => {
            Err(ApiError::conflict("Reservasi CIF sudah kedaluwarsa.").field("cif", "kedaluwarsa"))
        }
        Some(_) => {
            sqlx::query(
                "DELETE FROM debitur_cif_reservation
                  WHERE cif=$1 AND status='RESERVED' AND reserved_by=$2",
            )
            .bind(cif)
            .bind(user_id)
            .execute(&mut **tx)
            .await?;
            Ok(())
        }
    }
}

async fn allocate_locked(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>) -> ApiResult<String> {
    lock_alloc(tx).await?;
    reclaim_expired(tx).await?;
    match pick_candidate(tx).await? {
        None => Err(ApiError::conflict("Nomor CIF sudah habis.")),
        Some(Candidate::Free(cif)) => {
            sqlx::query("DELETE FROM debitur_cif_reservation WHERE cif=$1 AND status='FREE'")
                .bind(&cif)
                .execute(&mut **tx)
                .await?;
            Ok(cif)
        }
        Some(Candidate::Next(cif, n)) => {
            sqlx::query("UPDATE debitur_cif_counter SET last_allocated=$1 WHERE id=1")
                .bind(n)
                .execute(&mut **tx)
                .await?;
            Ok(cif)
        }
    }
}

async fn release_locked(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: uuid::Uuid,
    cif: &str,
) -> ApiResult<()> {
    lock_alloc(tx).await?;
    let res = sqlx::query(
        "UPDATE debitur_cif_reservation
            SET status='FREE', reserved_by=NULL, expires_at=NULL
          WHERE cif=$1 AND status='RESERVED' AND reserved_by=$2",
    )
    .bind(cif)
    .bind(user_id)
    .execute(&mut **tx)
    .await?;
    if res.rows_affected() > 0 {
        return Ok(());
    }

    let owner: Option<(String, Option<uuid::Uuid>)> =
        sqlx::query_as("SELECT status, reserved_by FROM debitur_cif_reservation WHERE cif=$1")
            .bind(cif)
            .fetch_optional(&mut **tx)
            .await?;
    match owner {
        Some((status, Some(uid))) if status == "RESERVED" && uid != user_id => {
            Err(ApiError::forbidden("CIF direservasi oleh pengguna lain."))
        }
        _ => Ok(()),
    }
}

/// Reserves a fresh number for `user_id` inside the caller's transaction.
pub async fn reserve_cif_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: uuid::Uuid,
) -> ApiResult<CifReservation> {
    reserve_locked(tx, user_id).await
}

/// Claims a previously reserved number for a new debtor row.
pub async fn consume_cif_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: uuid::Uuid,
    cif: &str,
) -> ApiResult<()> {
    consume_locked(tx, user_id, cif).await
}

/// Allocates and immediately claims a number when the client sends no CIF.
pub async fn allocate_cif_tx(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>) -> ApiResult<String> {
    allocate_locked(tx).await
}

/// Returns a reserved number to the pool. Idempotent for the owner.
pub async fn release_cif_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: uuid::Uuid,
    cif: &str,
) -> ApiResult<()> {
    release_locked(tx, user_id, cif).await
}

pub(super) async fn reserve_cif(
    State(st): State<AppState>,
    user: AuthUser,
) -> ApiResult<Json<CifReservation>> {
    user.require_role(&["ADMIN", "AO"])?;
    let mut tx = st.pool.begin().await?;
    let reservation = reserve_cif_tx(&mut tx, user.id).await?;
    tx.commit().await?;
    Ok(Json(reservation))
}

pub(super) async fn release_cif(
    State(st): State<AppState>,
    user: AuthUser,
    Path(cif): Path<String>,
) -> ApiResult<StatusCode> {
    user.require_role(&["ADMIN", "AO"])?;
    if !valid_cif(&cif) {
        return Err(bad("cif", "harus 16 digit"));
    }
    let mut tx = st.pool.begin().await?;
    release_cif_tx(&mut tx, user.id, &cif).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
