//! STEP read/write for OCCT solids — **owned by T2** (contract D6.2, D11).
//!
//! `write_step` serialises one handled solid to a text STEP (**AP242**, like the analytic writer —
//! register D01 closed in WP0.3); `read_step` is its mirror image. Both are thin wrappers around
//! cadrum, but neither trusts cadrum's `Ok`:
//!
//! * `write_step` returns `Ok(())` for an empty input iterator, so an empty buffer is refused here
//!   — an export that wrote nothing must never look like a successful export.
//! * the schema the writer actually declared is read back from the bytes (`FILE_SCHEMA`, contract
//!   D17): a file that is not AP242 is refused instead of being returned as an AP242 export.
//! * `Solid::read_step` returns **`Ok(vec![])`** when the payload contains no solid (it first tries
//!   to sew orphan faces, and gives up silently when that fails). Turning that into a handle would
//!   fabricate an empty part, so an empty entity list is refused (contract D11).
//! * The trait returns a single handle, so a payload with more than one solid is refused rather
//!   than silently taking the first one.
//! * A single imported solid is re-checked against an independent invariant (positive volume, at
//!   least one face) before it becomes a handle — an `Ok` from OCCT is not proof of a usable body.
//!
//! **Part name (register D04).** `GeometryKernelTrait::write_step(handle)` carries no name argument
//! (contract D16 #19), so this writer cannot know the caller's `part_name` and OpenCASCADE's own
//! header says `FILE_NAME('Open CASCADE Shape Model',…) / PRODUCT('COMPOUND',…)`. The product name
//! is therefore attached by the **export layer** (`aether_kernel::step_io::retitle_step_part_name`),
//! which retitles the analytic and the OCCT bytes with one rule — do not hard-code a part name here
//! (a constant would be a lie for every part but one), and do not let the internal `COMPOUND` name
//! reach a shipped file (WP-S12).

use std::io::Cursor;
use std::time::Instant;

use aether_contracts::{step_file_schema, StepSchema};
use cadrum::Solid;

use crate::budget::check_deadline;
use crate::OcctKernel;

/// Exports the solid behind `handle` as text STEP bytes (contract D16 #19).
pub(crate) fn write_step(kernel: &OcctKernel, handle: u64) -> Result<Vec<u8>, String> {
    write_step_with_deadline(kernel, handle, None)
}

/// [`write_step`] with a request wall-clock deadline (R03).
///
/// The writer is not started when the request budget has already run out, which matters because
/// the one-way analytic → OCCT bridge runs this call on every OCCT-first feature.
pub(crate) fn write_step_with_deadline(
    kernel: &OcctKernel,
    handle: u64,
    deadline: Option<Instant>,
) -> Result<Vec<u8>, String> {
    check_deadline(deadline, "write_step", "the STEP writer")?;
    let written = kernel.with_solid(handle, |solid| {
        let mut buffer: Vec<u8> = Vec::new();
        Solid::write_step([solid], &mut buffer)?;
        Ok::<_, cadrum::Error>(buffer)
    })?;
    let bytes =
        written.map_err(|error| format!("write_step: solid handle {handle} could not be written to STEP: {error}"))?;
    if bytes.is_empty() {
        // cadrum accepts an empty iterator and would report success for it; an empty export is a
        // silent data-loss bug, not a valid result (contract §6.7: never trust `Ok` alone).
        return Err(format!(
            "write_step: solid handle {handle} produced 0 STEP bytes; refusing to report an empty export as success"
        ));
    }
    // Contract D01/D17: both AETHER-CAD export paths must declare the same schema, and this build
    // asks OCCT for AP242DIS (`vendor/cadrum`). Read the declaration back out of the bytes: a
    // writer regression, or a cadrum upgrade that reverts the patch, must fail loudly instead of
    // shipping an AP214 file that the product then reports as AP242.
    match step_file_schema(&bytes) {
        Ok(StepSchema::Ap242) => Ok(bytes),
        Ok(other) => Err(format!(
            "write_step: solid handle {handle} was written as {} but this build requests AP242DIS; refusing to \
             return a file whose declared schema is not AP242 (contract D01/D17)",
            other.as_str()
        )),
        Err(error) => Err(format!(
            "write_step: the STEP bytes for solid handle {handle} carry no readable FILE_SCHEMA ({error}); refusing \
             to report a schema the file does not declare (contract D17)"
        )),
    }
}

/// Imports STEP bytes and returns a handle to the single imported solid (contract D11).
pub(crate) fn read_step(kernel: &OcctKernel, bytes: &[u8]) -> Result<u64, String> {
    read_step_with_deadline(kernel, bytes, None)
}

/// [`read_step`] with a request wall-clock deadline (R03).
///
/// A request over its budget does not pay for parsing the payload it bridged.
pub(crate) fn read_step_with_deadline(
    kernel: &OcctKernel,
    bytes: &[u8],
    deadline: Option<Instant>,
) -> Result<u64, String> {
    check_deadline(deadline, "read_step", "the STEP reader")?;
    if bytes.is_empty() {
        return Err("read_step: got an empty STEP buffer (0 bytes); refusing to import nothing".into());
    }
    let _occt = crate::OcctProcessGuard::acquire();

    let mut cursor = Cursor::new(bytes);
    let solids = Solid::read_step(&mut cursor)
        .map_err(|error| format!("read_step: the STEP payload could not be read: {error}"))?;

    match solids.len() {
        1 => {
            let solid = solids.into_iter().next().expect("len checked immediately above");
            // Independent invariant before the solid becomes a handle: a real import has material
            // and faces. This is the same defence contract D9.3 puts on the analytic side, applied
            // to OCCT's own reader so a degenerate payload cannot masquerade as a part.
            let volume = solid.volume();
            let face_count = solid.iter_face().count();
            if volume <= 0.0 || face_count == 0 {
                return Err(format!(
                    "read_step: the STEP payload yielded a degenerate solid (volume {volume}, {face_count} faces); \
                     refusing to import it as a body"
                ));
            }
            Ok(kernel.insert_new(solid))
        }
        0 => Err(format!(
            "read_step: the STEP payload ({} bytes) produced no solid; cadrum reports an empty entity list as \
             Ok(vec![]) and that must not become a handle (contract D11)",
            bytes.len()
        )),
        n => Err(format!(
            "read_step: the STEP payload contains more than one solid ({n}); the trait returns a single handle and \
             the first solid is not silently taken (contract D11)"
        )),
    }
}

#[cfg(test)]
mod step_schema_ap242 {
    //! Contract D01/D17 (WP0.3): the OCCT writer declares the same AP242 schema as the analytic
    //! writer, the file is an exact B-rep (`ADVANCED_FACE`, not the faceted `FACE_SURFACE`), and the
    //! schema switch does not cost transfer fidelity — the bytes survive `read_step` with the volume
    //! kept to 1e-6 relative.

    use aether_contracts::{step_file_schema, ConstructiveOpKind, GeometryKernelTrait, StepSchema};

    use crate::OcctKernel;

    #[test]
    fn occt_step_declares_ap242_and_roundtrips() {
        let kernel = OcctKernel::new();
        let base = kernel.create_box(100.0, 80.0, 50.0, "plate").unwrap();
        // Through hole: r = 5, axis +Z, from z = -5 to z = 55 so both ends exit the plate cleanly.
        let bore = kernel
            .create_cylinder(5.0, 60.0, [50.0, 40.0, -5.0], [0.0, 0.0, 1.0], "bore")
            .unwrap();
        let drilled = kernel
            .boolean_op(base, bore, ConstructiveOpKind::BooleanSubtract, "drill")
            .expect("drilling a through hole must succeed");

        let before = kernel.solid_metrics(drilled).unwrap().volume_mm3;
        let bytes = kernel.write_step(drilled).expect("write_step must succeed");
        let text = String::from_utf8_lossy(&bytes);

        assert_eq!(
            step_file_schema(&bytes).expect("the OCCT export must declare FILE_SCHEMA"),
            StepSchema::Ap242,
            "the OCCT writer must declare AP242, not OCCT's default AP214 (register D01)"
        );
        assert!(
            text.contains("MANIFOLD_SOLID_BREP"),
            "the AP242 export must stay a manifold solid B-rep"
        );
        assert!(
            text.contains("ADVANCED_FACE"),
            "the AP242 export must use ADVANCED_FACE (exact B-rep), not only FACE_SURFACE"
        );
        assert_eq!(
            text.matches("FACE_SURFACE(").count(),
            0,
            "the faceted FACE_SURFACE encoding must not appear in an exact solid export"
        );

        let reimported = kernel
            .read_step(&bytes)
            .expect("read_step must accept our own AP242 export");
        let after = kernel.solid_metrics(reimported).unwrap().volume_mm3;
        let relative = (after - before).abs() / before;
        println!(
            "[WP0.3] OCCT AP242 roundtrip volume before = {before:.15e}, after = {after:.15e}, rel = {relative:.6e}"
        );
        assert!(
            relative <= 1e-6,
            "AP242 roundtrip volume drift {relative:.3e} > 1e-6 (before {before:.15e}, after {after:.15e})"
        );
        assert!(
            kernel.solid_metrics(reimported).unwrap().is_watertight,
            "the reimported solid must still be watertight"
        );
    }
}

#[cfg(test)]
mod read_step_multi_solid {
    //! Contract D11 also refuses a payload with **more than one** solid, and that case cannot be
    //! built through the public trait (it writes one handle at a time). The crate-internal handle
    //! table lets this test build a two-solid STEP compound with cadrum directly and then hand it
    //! to [`super::read_step`], proving the refusal instead of only reasoning about it.

    use std::io::Cursor;

    use cadrum::{DVec3, Solid};

    use super::read_step;
    use crate::OcctKernel;

    /// Two disjoint 10 mm cubes serialised as one compound: the payload really carries two bodies.
    fn two_solid_step_payload() -> Vec<u8> {
        let a = Solid::cube(DVec3::ZERO, DVec3::new(10.0, 10.0, 10.0));
        let b = Solid::cube(DVec3::ZERO, DVec3::new(10.0, 10.0, 10.0)).translate(DVec3::new(20.0, 0.0, 0.0));
        let mut payload = Vec::new();
        Solid::write_step([&a, &b], &mut payload).expect("a two-solid compound must be writable");
        payload
    }

    #[test]
    fn a_payload_with_two_solids_is_refused() {
        let payload = two_solid_step_payload();
        let parsed = Solid::read_step(&mut Cursor::new(&payload)).expect("the payload must parse");
        println!(
            "[T2] two-solid STEP parsed into {} solid(s), {} bytes",
            parsed.len(),
            payload.len()
        );
        assert_eq!(
            parsed.len(),
            2,
            "the probe only proves the refusal if cadrum really surfaces two solids"
        );

        let kernel = OcctKernel::new();
        match read_step(&kernel, &payload) {
            Ok(handle) => panic!("a STEP payload with two solids must be refused, got handle {handle}"),
            Err(error) => {
                println!("[T2] read_step(two solids) error = {error}");
                assert!(
                    error.contains("more than one"),
                    "the refusal must say the payload holds more than one solid, got: {error}"
                );
            }
        }
    }
}
