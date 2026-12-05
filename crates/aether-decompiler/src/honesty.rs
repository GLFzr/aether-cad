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
//!   and % to a decompilation result, and fails closed
//!   ([`DecompileError::Unverifiable`]) when the volumes cannot support a verdict;
//! * [`decompile_snapshot`] — the checked decompilation entry point. Unlike the legacy
//!   [`crate::codegen::generate_aether_dsl`] string function it refuses to emit a module whose
//!   generated parameter names collide (the `.aether` evaluator requires unique parameter names
//!   and rejects duplicates, so the emitted module would be invalid);
//! * [`decompile_snapshot_verified`] — the fully honest round trip: decompile, re-evaluate the
//!   emitted DSL through a caller-supplied reconstruction, and return the result tagged with
//!   `lossy` plus the measured error.
//!
//! The library itself stays evaluator-free: `aether-decompiler` does not link the DSL
//! parser/evaluator, so the reconstruction volume is injected by the caller (the crate's own
//! tests implement that with `aether-lang`). At this layer the verdict is only as honest as the
//! injected measurement — this crate cannot force a caller to really re-evaluate anything, and
//! passing the source volume back verbatim would produce an artificial `lossy: false`. The
//! product path (`aether_decompile_step_to_dsl` in `aether-mcp`) closes that gap by re-evaluating
//! the emitted DSL with a private kernel/evaluator pair before it reports `lossy`/`degraded`.
//! An undecidable round trip (unusable source or reconstructed volume) is an
//! [`DecompileError::Unverifiable`], never `lossy: false`.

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
    /// The `.aether` evaluator requires unique parameter names and rejects duplicates
    /// ("Duplicate parameter ...: parameter names must be unique"), so emitting the module would
    /// produce an artifact that cannot be evaluated; under the older lenient evaluator the same
    /// duplicate silently overwrote the earlier value and rebuilt a *different* solid. Either way
    /// the module is not a sound reconstruction, so it is refused instead of emitted.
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
                "duplicate parameter name `{name}` generated {occurrences} times: the .aether evaluator \
                 requires unique parameter names (a duplicate declaration makes the module invalid), so the \
                 decompiled model cannot be emitted; refusing to return an invalid module"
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
    ///
    /// Fails closed with [`DecompileError::Unverifiable`] when the volumes cannot support a
    /// decision: a source volume that is not finite and strictly positive, or a reconstructed
    /// volume that is not finite and non-negative. Such a round trip is *undecidable* and must
    /// never be reported as an exact rebuild (`lossy: false`). A decidable zero-volume
    /// reconstruction against a positive source volume is an extreme loss (a −100 % error), so it
    /// is reported as lossy.
    pub fn assess_reconstruction(
        &self,
        reconstructed_volume_mm3: f64,
    ) -> Result<ReconstructionAssessment, DecompileError> {
        if !self.source_volume_mm3.is_finite() || self.source_volume_mm3 <= 0.0 {
            return Err(DecompileError::Unverifiable {
                reason: format!(
                    "source volume is not a usable positive finite number ({} mm^3), so the round-trip \
                     volume error is undecidable and no exact/lossy verdict may be reported",
                    self.source_volume_mm3
                ),
            });
        }
        if !reconstructed_volume_mm3.is_finite() || reconstructed_volume_mm3 < 0.0 {
            return Err(DecompileError::Unverifiable {
                reason: format!(
                    "reconstructed volume is not a usable non-negative finite number ({} mm^3), so the \
                     round-trip volume error is undecidable and no exact/lossy verdict may be reported",
                    reconstructed_volume_mm3
                ),
            });
        }
        let volume_error_mm3 = reconstructed_volume_mm3 - self.source_volume_mm3;
        let volume_error_percent = volume_error_mm3 / self.source_volume_mm3 * 100.0;
        let absolute_volume_error_percent = volume_error_percent.abs();
        let lossy = absolute_volume_error_percent > LOSSY_VOLUME_ERROR_THRESHOLD_PERCENT;
        Ok(ReconstructionAssessment {
            source_volume_mm3: self.source_volume_mm3,
            reconstructed_volume_mm3,
            volume_error_mm3,
            volume_error_percent,
            absolute_volume_error_percent,
            lossy,
            threshold_percent: LOSSY_VOLUME_ERROR_THRESHOLD_PERCENT,
        })
    }
}

/// Honest verdict of a decompilation round trip.
///
/// Only produced for *decidable* round trips: unusable (non-finite / non-positive source, or
/// non-finite / negative reconstructed) volumes are [`DecompileError::Unverifiable`] instead, so
/// `lossy: false` always means "measured and within the threshold", never "could not measure".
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
/// names instead of emitting an invalid module the evaluator would reject.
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
    let assessment = decompilation.assess_reconstruction(reconstructed_volume_mm3)?;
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
