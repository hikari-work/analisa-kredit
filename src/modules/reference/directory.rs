//! Directory and audit: the audit log plus the AO and unit lists.

use super::*;

pub(super) async fn audit_log(
    State(st): State<AppState>,
    user: AuthUser,
    Query(q): Query<AuditQuery>,
) -> ApiResult<Json<Items<AuditRow>>> {
    user.require_role(&["AUDITOR"])?;
    let from = parse_date(q.dari, "dari")?;
    let to = parse_date(q.sampai, "sampai")?;
    let rows = sqlx::query_as::<_, AuditRow>(
        "SELECT id, aktor, aksi, entitas, entitas_id, perubahan, created_at
           FROM audit_log
          WHERE ($1::text IS NULL OR entitas=$1)
            AND ($2::text IS NULL OR entitas_id=$2)
            AND ($3::text IS NULL OR aktor=$3)
            AND ($4::date IS NULL OR created_at >= $4::date)
            AND ($5::date IS NULL OR created_at < ($5::date + 1))
          ORDER BY id DESC LIMIT 200",
    )
    .bind(optional(q.entitas))
    .bind(optional(q.entitas_id))
    .bind(optional(q.aktor))
    .bind(from)
    .bind(to)
    .fetch_all(&st.pool)
    .await?;
    Ok(Json(Items::new(rows)))
}

pub(super) async fn ao(
    State(st): State<AppState>,
    _user: AuthUser,
    Query(q): Query<QQuery>,
) -> ApiResult<Cached<Vec<IdName>>> {
    let rows = sqlx::query_as::<_, IdName>(
        "SELECT username::text AS id, nama FROM pengguna
          WHERE role='AO' AND aktif AND deleted_at IS NULL
            AND ($1::text IS NULL OR lower(f_unaccent(nama)) LIKE '%' || lower(f_unaccent($1)) || '%'
                 OR username::text LIKE '%' || $1 || '%')
          ORDER BY nama",
    )
    .bind(optional(q.q))
    .fetch_all(&st.pool)
    .await?;
    Ok(Cached(rows))
}

pub(super) async fn unit(
    State(st): State<AppState>,
    _user: AuthUser,
    Query(q): Query<QQuery>,
) -> ApiResult<Cached<Vec<IdName>>> {
    let rows = sqlx::query_as::<_, IdName>(
        "SELECT kode AS id, nama FROM ref_kantor
          WHERE aktif
            AND ($1::text IS NULL OR lower(f_unaccent(nama)) LIKE '%' || lower(f_unaccent($1)) || '%'
                 OR kode LIKE '%' || $1 || '%')
          ORDER BY kode",
    )
    .bind(optional(q.q))
    .fetch_all(&st.pool)
    .await?;
    Ok(Cached(rows))
}
