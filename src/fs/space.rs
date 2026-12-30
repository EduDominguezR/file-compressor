//! Un único temporal: no se duplica el tamaño al publicar.
//! La muestra orienta el espacio requerido; sin ella solo bloquea el mínimo de metadatos.
//! `work_upper` conserva una referencia teórica, no es el umbral de aviso.

use std::path::Path;

use sysinfo::Disks;

use crate::engine::mode::Mode;
use crate::engine::reader_zip::ZipInfo;
use crate::error::{Error, Result};
use crate::util::human_size;

const MARGIN: u64 = 64 * 1024 * 1024;

/// Sobrecoste por entrada de los contenedores (TAR: cabecera 512 + relleno ≤ 512; 7z: metadatos).
fn per_entry_overhead(mode: Mode) -> u64 {
    match mode {
        Mode::Fast => 1024,
        Mode::Max => 128,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Ok,
    /// Se puede continuar, pero el espacio podría no bastar en el peor caso.
    Warn(String),
    Insufficient,
}

#[derive(Debug, Clone)]
pub struct SpacePlan {
    pub zip_size: u64,
    pub uncompressed: u64,
    pub entries: u64,
    pub mode: Mode,
    /// Cota superior del espacio de trabajo (= tamaño máximo posible del temporal/final).
    pub work_upper: u64,
    /// Estimación heurística del tamaño final.
    pub likely: u64,
    /// Umbral operativo estimado con margen, no una garantía matemática.
    pub floor: u64,
    /// `None` si no se pudo determinar.
    pub available: Option<u64>,
    pub verdict: Verdict,
}

pub fn plan(info: &ZipInfo, mode: Mode, available: Option<u64>) -> SpacePlan {
    plan_with_estimate(info, mode, available, None)
}

pub fn plan_with_estimate(
    info: &ZipInfo,
    mode: Mode,
    available: Option<u64>,
    estimate: Option<u64>,
) -> SpacePlan {
    let overhead = info.entries.saturating_mul(per_entry_overhead(mode));
    // Peor caso: datos incompresibles. zstd/LZMA2 añaden ~1 % como mucho al almacenar bloques.
    let expansion = info.total_bytes / 100;
    let work_upper = info
        .total_bytes
        .saturating_add(expansion)
        .saturating_add(overhead)
        .saturating_add(MARGIN);
    let likely = estimate
        .unwrap_or(info.compressed_total)
        .saturating_add(overhead);
    // Sin muestra, el tamaño comprimido original orienta pero no justifica bloquear.
    let floor = if estimate.is_some() {
        likely.saturating_add(MARGIN.min(likely / 10 + 1024 * 1024))
    } else {
        overhead.saturating_add(1024 * 1024)
    };
    let comfortable = likely.saturating_add(likely / 5).saturating_add(MARGIN);

    let verdict = match available {
        None => Verdict::Warn(
            "No se pudo determinar el espacio libre del destino; se continuará y, si el disco se llena, la operación se detendrá sin dejar archivos incompletos."
                .into(),
        ),
        Some(a) if a < floor => Verdict::Insufficient,
        Some(a) if a < comfortable => Verdict::Warn(format!(
            "Hay {} libres; se necesitan aproximadamente {} con margen. El resultado puede variar. Libera espacio o elige otra carpeta de destino; puedes continuar.",
            human_size(a),
            human_size(comfortable)
        )),
        Some(_) => Verdict::Ok,
    };

    SpacePlan {
        zip_size: info.zip_size,
        uncompressed: info.total_bytes,
        entries: info.entries,
        mode,
        work_upper,
        likely,
        floor,
        available,
        verdict,
    }
}

impl SpacePlan {
    /// `Err(InsufficientSpace)` solo si el veredicto es `Insufficient`.
    pub fn ensure_feasible(&self) -> Result<()> {
        if self.verdict == Verdict::Insufficient {
            Err(Error::InsufficientSpace {
                needed: human_size(self.floor),
                available: human_size(self.available.unwrap_or(0)),
            })
        } else {
            Ok(())
        }
    }

    pub fn warning(&self) -> Option<&str> {
        match &self.verdict {
            Verdict::Warn(m) => Some(m),
            _ => None,
        }
    }
}

/// Espacio libre del disco que contiene `dir`. `None` si no se pudo determinar.
/// (Operación potencialmente lenta: no llamar desde el hilo de la interfaz.)
pub fn free_space(dir: &Path) -> Option<u64> {
    let canon = dir.canonicalize().ok()?;
    let mut s = canon.to_string_lossy().into_owned();
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        s = stripped.to_string(); // prefijo verbatim de Windows
    }
    let norm = |x: &str| {
        if cfg!(windows) {
            x.to_lowercase()
        } else {
            x.to_string()
        }
    };
    let target = norm(&s);

    let disks = Disks::new_with_refreshed_list();
    disks
        .list()
        .iter()
        .filter_map(|d| {
            let mp = norm(&d.mount_point().to_string_lossy());
            target
                .starts_with(&mp)
                .then(|| (mp.len(), d.available_space()))
        })
        .max_by_key(|(len, _)| *len)
        .map(|(_, avail)| avail)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(zip: u64, total: u64, entries: u64) -> ZipInfo {
        ZipInfo {
            zip_size: zip,
            entries,
            files: entries,
            total_bytes: total,
            precompressed_bytes: 0,
            symlinks: 0,
            compressed_total: zip,
        }
    }

    #[test]
    fn uses_uncompressed_size_for_upper_bound_not_zip_size() {
        let p = plan(
            &info(1_000_000, 50_000_000_000, 10),
            Mode::Fast,
            Some(u64::MAX),
        );
        assert!(p.work_upper > 50_000_000_000);
        assert!(p.likely < 2_000_000);
        assert_eq!(p.verdict, Verdict::Ok);
    }

    #[test]
    fn warns_instead_of_rejecting_when_between_floor_and_upper() {
        let i = info(10_000_000_000, 40_000_000_000, 100);
        let p = plan_with_estimate(&i, Mode::Max, Some(11_500_000_000), Some(10_000_000_000));
        assert!(matches!(p.verdict, Verdict::Warn(_)), "{:?}", p.verdict);
        assert!(p.ensure_feasible().is_ok());
        assert!(p.warning().is_some());
    }

    #[test]
    fn rejects_when_below_plausible_floor() {
        let i = info(10_000_000_000, 40_000_000_000, 100);
        let p = plan_with_estimate(&i, Mode::Max, Some(1_000_000_000), Some(2_000_000_000));
        assert_eq!(p.verdict, Verdict::Insufficient);
        assert!(matches!(
            p.ensure_feasible(),
            Err(Error::InsufficientSpace { .. })
        ));
    }

    #[test]
    fn unknown_space_warns_but_does_not_block() {
        let p = plan(&info(1_000, 2_000, 1), Mode::Fast, None);
        assert!(matches!(p.verdict, Verdict::Warn(_)));
        assert!(p.ensure_feasible().is_ok());
    }

    #[test]
    fn tar_overhead_is_larger_than_7z_per_entry() {
        let i = info(1_000, 1_000, 1_000_000);
        assert!(
            plan(&i, Mode::Fast, Some(u64::MAX)).work_upper
                > plan(&i, Mode::Max, Some(u64::MAX)).work_upper
        );
    }

    #[test]
    fn max_far_below_zip_is_allowed() {
        let i = info(10_000_000_000, 40_000_000_000, 100);
        let p = plan_with_estimate(&i, Mode::Max, Some(500_000_000), Some(100_000_000));
        assert_eq!(p.verdict, Verdict::Ok);
        assert!(p.likely < i.zip_size / 2);
    }

    #[test]
    fn compressed_zip_does_not_require_uncompressed_space() {
        let i = info(5_000_000_000, 20_000_000_000, 100);
        let p = plan_with_estimate(&i, Mode::Fast, Some(6_000_000_000), Some(4_000_000_000));
        assert_eq!(p.verdict, Verdict::Ok);
        assert!(p.work_upper > 20_000_000_000);
    }

    #[test]
    fn no_sample_does_not_block_based_on_zip_fraction() {
        let p = plan(
            &info(10_000_000_000, 40_000_000_000, 100),
            Mode::Max,
            Some(500_000_000),
        );
        assert!(matches!(p.verdict, Verdict::Warn(_)));
    }

    #[test]
    fn near_full_blocks_and_unknown_warns_with_sample() {
        let i = info(1000, 2000, 1);
        assert_eq!(
            plan_with_estimate(&i, Mode::Fast, Some(1024), Some(2000)).verdict,
            Verdict::Insufficient
        );
        assert!(matches!(
            plan_with_estimate(&i, Mode::Fast, None, Some(2000)).verdict,
            Verdict::Warn(_)
        ));
    }

    #[test]
    fn output_can_exceed_original_without_double_counting() {
        let i = info(1000, 2000, 1);
        let p = plan_with_estimate(&i, Mode::Fast, Some(u64::MAX), Some(2100));
        assert_eq!(p.likely, 2100 + 1024);
    }
}
