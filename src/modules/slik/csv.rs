//! CSV splitting and row parsing for SLIK import.

use super::*;

pub(super) fn csv_split(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quote = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if in_quote => {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cur.push('"');
                } else {
                    in_quote = false;
                }
            }
            '"' if cur.is_empty() => in_quote = true,
            ',' if !in_quote => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out
}

pub(super) fn row_input(f: &[String]) -> Result<SlikInput, String> {
    let cell = |i: usize| f[i].trim().to_string();
    let req = |i: usize, k: &str| -> Result<String, String> {
        let v = cell(i);
        if v.is_empty() {
            Err(format!("{k} wajib diisi"))
        } else {
            Ok(v)
        }
    };
    let en = |i: usize, k: &str, table: &[(&'static str, &'static str)]| {
        let v = cell(i);
        if v.is_empty() {
            Ok(None)
        } else {
            norm_enum(&v, table)
                .map(Some)
                .ok_or_else(|| format!("{k} tidak dikenal"))
        }
    };
    let num = |i: usize, k: &str| -> Result<Decimal, String> {
        dec_field(&f[i]).ok_or_else(|| format!("{k} harus angka"))
    };

    let term = {
        let v = cell(5);
        if v.is_empty() {
            None
        } else {
            let n: i16 = v
                .parse()
                .map_err(|_| "jangka_waktu harus bilangan bulat".to_string())?;
            if n < 0 {
                return Err("jangka_waktu tidak boleh negatif".into());
            }
            Some(n)
        }
    };
    let merged = bool_str(&f[14]).ok_or_else(|| "digabung harus y/n".to_string())?;
    let description = {
        let v = cell(15);
        if v.is_empty() { None } else { Some(v) }
    };

    Ok(SlikInput {
        status_milik: en(0, "status_milik", OWNERSHIP_STATUS)?.ok_or("status_milik wajib diisi")?,
        nama_pemilik: req(1, "nama_pemilik")?,
        kode_ljk: req(2, "kode_ljk")?,
        nomor_pinjaman: {
            let v = cell(3);
            if v.is_empty() { None } else { Some(v) }
        },
        sistem_angsuran: en(4, "sistem_angsuran", INSTALLMENT_SYSTEM)?,
        jangka_waktu: term,
        kualitas: en(6, "kualitas", QUALITY)?.ok_or("kualitas wajib diisi")?,
        jenis_penggunaan: en(7, "jenis_penggunaan", USAGE_KIND)?,
        plafon: num(8, "plafon")?,
        bakidebet: num(9, "bakidebet")?,
        tunggakan_bunga: num(10, "tunggakan_bunga")?,
        tunggakan_pokok: num(11, "tunggakan_pokok")?,
        total_angsuran: num(12, "total_angsuran")?,
        status_permohonan: en(13, "status_permohonan", APPLICATION_STATUS)?
            .ok_or("status_permohonan wajib diisi")?,
        digabung: merged,
        keterangan: description,
    })
}

pub(super) fn row_err(line_number: usize, msg: impl Into<String>) -> ApiError {
    let msg = msg.into();
    ApiError::validation(format!("Baris {line_number}: {msg}"))
        .field("baris", line_number.to_string())
        .field("pesan", msg)
}
