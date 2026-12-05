//! Decompilation honesty (WP-S10 / register A09).
//!
//! The AAG recogniser is a *lossy* inverse of the forward feature pipeline: a STEP/B-Rep dumb
//! solid can be recognised into a feature list whose re-evaluated `.aether` module has a
//! different volume. The decompiler must never report such a round trip as an unqualified
//! success. This module adds the missing honesty surface:
//!
//! * [`LOSSY_VOLUME_ERROR_THRESHOLD_PERCENT`] — the volume-error threshold (0.1 %) above which a
//!   reconstruction is declared lossy;
//! * [`Decompilation::assess_reconstruction`] — attaches the *actual* signed volume error in mm³
//!   and % to a decompilation result;
//! * [`decompile_snapshot`] — the checked decompilation entry point. Unlike the legacy
//!   [`crate::codegen::generate_aether_dsl`] string function it refuses to emit a module whose
//!   generated parameter names collide (duplicate parameter names are silently overwritten by the
//!   evaluator's parameter map, turning a decompiled part into a different solid);
//! * [`decompile_snapshot_verified`] — the fully honest round trip: decompile, re-evaluate the
//!   emitted DSL through a caller-supplied reconstruction, and return the result tagged with
//!   `lossy` plus the measured error.
//!
//! The module deliberately stays evaluator-free: `aether-decompiler` must not link the DSL
//! parser/evaluator, so callers inject the reconstruction (the crate's own tests implement it
//! with `aether-lang`). That keeps the trust boundary explicit — a caller cannot obtain a
//! `lossy: false` verdict without actually re-evaluating the DSL.

use serde::{Deserialize, Serialize};
use std::fmt;

use aether_contracts::ConstructiveStepSnapshot;

use crate::aag::AttributedAdjacencyGraph;
use crate::codegen::try_generate_module;
use crate::recognizer::{FeatureRecognizer, RecognizedFeature};

/// Relative volume error above which a decompiled round trip is reported as lossy.
///
/// The plan (V3 §4.2 WP-S10) fixes this at 0.1 %. It is a *reporting* threshold, not a
/// correctness gate: a lossy round trip is still a successful decompilation, it is just labelled
/// with its real error instead of being passed off as exact.
pub const LOSSY_VOLUME_ERROR_THRESHOLD_PERCENT: f64 = 0.1;

/// Errors that make a decompilation result unfit to return.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DecompileError {
    /// Two generated `.aether` parameters would be declared under the same name.
    ///
    /// The evaluator builds its parameter environment with `HashMap::insert`, so a duplicate
    /// declaration silently overwrites the earlier value: the decompiled module then rebuilds a
    /// *different* solid without any diagnostic. Refusing is the only honest option.
    DuplicateParameter { name: String, occurrences: usize },
    /// The emitted DSL could not be re-evaluated, so the round trip cannot be verified.
    ///
    /// This is a refusal to certify, not a claim that the part is lossless: when the reconstruction
    /// cannot run, the decompiler cannot report a real volume error and must not report success.
    Unverifiable { reason: String },
}

impl fmt::Display for DecompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateParameter { name, occurrences } => write!(
                f,
                "duplicate parameter name `{name}` generated {occurrences} times: the .aether \
                 evaluator silently keeps only the last declaration, so the decompiled model would \
                 rebuild a different solid; refusing to return a lossy-by-construction module"
            ),
            Self::Unverifiable { reason } => write!(
                f,
                "decompiled DSL could not be re-evaluated, so the reconstruction cannot be verified \
                 and no lossy/exact verdict may be reported: {reason}"
            ),
        }
    }
}

impl std::error::Error for DecompileError {}

/// A decompilation that has not been re-evaluated yet.
///
/// It carries the emitted DSL, the generated parameter names, and the source solid volume
/// captured from the input snapshot. Call [`Self::assess_reconstruction`] with the volume of the
/// re-evaluated DSL to obtain the honest lossy verdict.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Decompilation {
    pub part_name: String,
    pub dsl: String,
    /// Generated `.aether` parameter names, in declaration order (duplicates are refused).
    pub parameters: Vec<String>,
    pub features: Vec<RecognizedFeature>,
    pub feature_count: usize,
    /// Volume of the source B-Rep/solid the DSL was decompiled from, in mm³.
    pub source_volume_mm3: f64,
}

impl Decompilation {
    /// Attach the measured volume error of the re-evaluated DSL to this decompilation.
    ///
    /// `reconstructed_volume_mm3` is the volume of the solid produced by evaluating [`Self::dsl`]
    /// — it must come from an actual reconstruction, never be assumed equal to the source volume.
    pub fn assess_reconstruction(&self, reconstructed_volume_mm3: f64) -> ReconstructionAssessment {
        let volume_error_mm3 = reconstructed_volume_mm3 - self.source_volume_mm3;
        let volume_error_percent = if self.source_volume_mm3.abs() > f64::EPSILON {
            volume_error_mm3 / self.source_volume_mm3 * 100.0
        } else {
            0.0
        };
        let absolute_volume_error_percent = volume_error_percent.abs();
        // A non-finite error means the reconstruction produced garbage or the source volume was
        // unusable: that must never be reported as an exact (lossy: false) result.
        let lossy = !absolute_volume_error_percent.is_finite()
            || absolute_volume_error_percent > LOSSY_VOLUME_ERROR_THRESHOLD_PERCENT;
        ReconstructionAssessment {
            source_volume_mm3: self.source_volume_mm3,
            reconstructed_volume_mm3,
            volume_error_mm3,
            volume_error_percent,
            absolute_volume_error_percent,
            lossy,
            threshold_percent: LOSSY_VOLUME_ERROR_THRESHOLD_PERCENT,
        }
    }
}

/// Honest verdict of a decompilation round trip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReconstructionAssessment {
    pub source_volume_mm3: f64,
    pub reconstructed_volume_mm3: f64,
    /// Signed volume error `reconstructed - source`, in mm³ (positive = decompiled part is bigger).
    pub volume_error_mm3: f64,
    /// Signed relative volume error in percent.
    pub volume_error_percent: f64,
    /// Absolute relative volume error in percent (what `lossy` is measured on).
    pub absolute_volume_error_percent: f64,
    /// True when the round trip exceeds [`LOSSY_VOLUME_ERROR_THRESHOLD_PERCENT`].
    pub lossy: bool,
    pub threshold_percent: f64,
}

/// Fully honest decompilation: the emitted DSL plus the measured reconstruction verdict.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VerifiedDecompilation {
    pub part_name: String,
    pub dsl: String,
    pub parameters: Vec<String>,
    pub feature_count: usize,
    pub source_volume_mm3: f64,
    pub reconstructed_volume_mm3: f64,
    pub volume_error_mm3: f64,
    pub volume_error_percent: f64,
    pub absolute_volume_error_percent: f64,
    pub lossy: bool,
    pub threshold_percent: f64,
}

/// Checked decompilation of one evaluated snapshot.
///
/// Unlike [`crate::codegen::generate_aether_dsl`], this entry point refuses duplicate parameter
/// names instead of emitting a module the evaluator would silently mis-read.
pub fn decompile_snapshot(
    part_name: &str,
    snapshot: &ConstructiveStepSnapshot,
) -> Result<Decompilation, DecompileError> {
    let mut aag = AttributedAdjacencyGraph::from_contracts(&snapshot.faces, &snapshot.edges);
    let features = FeatureRecognizer::recognize_features(&mut aag);
    let module = try_generate_module(part_name, &features)?;
    Ok(Decompilation {
        part_name: part_name.to_string(),
        dsl: module.dsl,
        parameters: module.parameters,
        feature_count: features.len(),
        features,
        source_volume_mm3: snapshot.volume_after_mm3,
    })
}

/// Decompile a snapshot and verify the round trip by re-evaluating the emitted DSL.
///
/// `reconstruct` must evaluate the emitted DSL and return the volume (mm³) of the resulting
/// solid. Any reconstruction failure is surfaced as [`DecompileError::Unverifiable`] — the
/// decompiler refuses to certify a result it could not measure.
pub fn decompile_snapshot_verified<F>(
    part_name: &str,
    snapshot: &ConstructiveStepSnapshot,
    reconstruct: F,
) -> Result<VerifiedDecompilation, DecompileError>
where
    F: FnOnce(&str) -> Result<f64, String>,
{
    let decompilation = decompile_snapshot(part_name, snapshot)?;
    let reconstructed_volume_mm3 =
        reconstruct(&decompilation.dsl).map_err(|reason| DecompileError::Unverifiable { reason })?;
    let assessment = decompilation.assess_reconstruction(reconstructed_volume_mm3);
    Ok(VerifiedDecompilation {
        part_name: decompilation.part_name,
        dsl: decompilation.dsl,
        parameters: decompilation.parameters,
        feature_count: decompilation.feature_count,
        source_volume_mm3: assessment.source_volume_mm3,
        reconstructed_volume_mm3: assessment.reconstructed_volume_mm3,
        volume_error_mm3: assessment.volume_error_mm3,
        volume_error_percent: assessment.volume_error_percent,
        absolute_volume_error_percent: assessment.absolute_volume_error_percent,
        lossy: assessment.lossy,
        threshold_percent: assessment.threshold_percent,
    })
}
