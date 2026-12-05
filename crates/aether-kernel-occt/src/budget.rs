//! Request-level wall-clock budget and partial-result ledger (**R02 / R03**).
//!
//! The product evaluates a `.aether` request as a chain of kernel operations. Two defects were
//! registered against that shape (see `docs/evidence/plan_audit/register.json`):
//!
//! * **R02** — a failure returns no partial results: the steps that already completed are thrown
//!   away and the caller only sees an `Err`.
//! * **R03** — there is no request-level timeout or cancellation: a long OCCT feature runs to
//!   completion (the independent exam measured 83–177 s evaluations) and nothing can stop it.
//!
//! This module is the shared infrastructure for both. It is deliberately independent of
//! `cadrum`/OCCT so the OCCT crate can compile without the `occt` feature, and so `AutoKernel` can
//! reuse the exact same types ([`RequestBudget`], [`BudgetedRequest`], [`RequestOutcome`]) for its
//! own handle namespace.
//!
//! # Semantics
//!
//! * A [`RequestBudget`] is an absolute wall-clock [`Instant`] deadline plus the original limit.
//! * [`BudgetedRequest::run_step`] checks the deadline **before** the step starts and **after** it
//!   returns:
//!   - if the deadline has passed before a step, the step is never started and the request ends
//!     with an explicit `request budget exceeded: …` error;
//!   - if a step runs past the deadline but still produces a result, the result is kept in the
//!     ledger and the request ends with an explicit timeout error instead of continuing to burn
//!     more request time;
//!   - an ordinary step failure ends the request with that step's own error; the completed steps
//!     stay in the ledger ([`RequestOutcome::completed`]) instead of being lost (R02).
//! * The deadline is handed to the step closure as `Some(Instant)`; deadline-aware kernel calls
//!   (`OcctKernel::apply_fillet_with_deadline`, `AutoKernel::apply_fillet_with_deadline`, …) check
//!   it at their own internal stage boundaries, so a long OCCT feature is abandoned *before* its
//!   expensive `BRepFilletAPI_MakeFillet`-class call whenever the budget has already run out.
//!
//! # Honest limitation
//!
//! A single blocking third-party OCCT call cannot be pre-empted from Rust: cadrum exposes no
//! interrupt/progress hook (`BRepFilletAPI_MakeFillet` is a single synchronous C++ call). The
//! budget therefore bounds the *request* — it is checked between every step and at every stage
//! boundary inside a feature — and reports an overrun, but it cannot abort inside one C++ call
//! that has already started. That is stated here so no caller mistakes this for hard pre-emption.

use std::time::{Duration, Instant};

/// Every budget-expiry error message starts with this marker, so a caller can classify a timeout
/// without a second error type (the kernel trait is `Result<_, String>`).
pub const BUDGET_EXCEEDED_PREFIX: &str = "request budget exceeded";

/// Cancellation message marker, the sibling of [`BUDGET_EXCEEDED_PREFIX`] (R03 "取消").
pub const REQUEST_CANCELLED_PREFIX: &str = "request cancelled";

/// Refuses the operation when the caller's absolute `deadline` has already passed.
///
/// `operation` names the kernel method (`"apply_fillet"`) and `stage` names the work that was about
/// to start (`"the rolling-ball fillet"`); both appear verbatim in the error text.
pub fn check_deadline(deadline: Option<Instant>, operation: &str, stage: &str) -> Result<(), String> {
    match deadline {
        Some(deadline) if Instant::now() >= deadline => Err(format!(
            "{operation}: {BUDGET_EXCEEDED_PREFIX}: the request's wall-clock deadline passed before \
             {stage}; the operation is abandoned instead of spending the rest of the request budget \
             on it (R03)"
        )),
        _ => Ok(()),
    }
}

/// A request-level wall-clock budget (R03).
///
/// Copyable on purpose: a step closure receives the deadline while the ledger keeps owning the
/// budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequestBudget {
    limit: Duration,
    deadline: Instant,
}

impl RequestBudget {
    /// A budget that starts now and runs for `limit`.
    pub fn from_duration(limit: Duration) -> Self {
        let started = Instant::now();
        Self {
            limit,
            deadline: started + limit,
        }
    }

    /// [`RequestBudget::from_duration`] in milliseconds.
    pub fn from_millis(millis: u64) -> Self {
        Self::from_duration(Duration::from_millis(millis))
    }

    /// A budget for a caller-supplied absolute deadline (for example one shared with a server
    /// watchdog). The reported `limit` is the time that was left when the budget was created.
    pub fn with_deadline(deadline: Instant) -> Self {
        Self {
            limit: deadline.saturating_duration_since(Instant::now()),
            deadline,
        }
    }

    /// The original budget limit.
    pub fn limit(&self) -> Duration {
        self.limit
    }

    /// The absolute wall-clock deadline.
    pub fn deadline(&self) -> Instant {
        self.deadline
    }

    /// Time left before the deadline (`0` once it has passed).
    pub fn remaining(&self) -> Duration {
        self.deadline.saturating_duration_since(Instant::now())
    }

    /// True when the wall-clock deadline has been reached.
    pub fn expired(&self) -> bool {
        Instant::now() >= self.deadline
    }
}

/// One step that completed before the request stopped (R02 partial result).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletedStep {
    /// Zero-based position of the step in the request.
    pub index: usize,
    /// The feature name the caller supplied (`"apply_fillet"`, `"boolean_op"`, …).
    pub feature: String,
    /// The kernel handle the step produced; it stays valid in the owning kernel's handle table.
    pub handle: u64,
    /// Measured wall-clock time the step took.
    pub elapsed: Duration,
}

/// The result of a request that stopped early: the steps that completed **plus** an explicit
/// reason (R02/R03). [`RequestOutcome::is_ok`] is false exactly when `error` is `Some`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestOutcome {
    /// Every step that completed, in request order. These handles are live results, not orphans.
    pub completed: Vec<CompletedStep>,
    /// Why the request stopped: a step failure, a budget overrun or a cancellation.
    pub error: Option<String>,
    /// True when the request stopped because its wall-clock budget was exhausted.
    pub timed_out: bool,
    /// True when the request stopped because a supervisor cancelled it.
    pub cancelled: bool,
}

impl RequestOutcome {
    /// True when every planned step succeeded inside the budget.
    pub fn is_ok(&self) -> bool {
        self.error.is_none()
    }

    /// The handles of the completed steps, in request order.
    pub fn completed_handles(&self) -> Vec<u64> {
        self.completed.iter().map(|step| step.handle).collect()
    }

    /// The handle of the last completed step — the part as far as the request got.
    pub fn last_handle(&self) -> Option<u64> {
        self.completed.last().map(|step| step.handle)
    }

    /// The explicit error reason, if the request stopped early.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }
}

/// A request-scoped budget plus the ledger of completed steps (R02/R03).
///
/// The closure of [`Self::run_step`] runs the actual kernel call; `finish` hands the caller **both**
/// halves of the outcome — the steps that completed and the reason the request stopped — so a
/// failure or a timeout never discards finished work (R02):
///
/// ```
/// use aether_kernel_occt::budget::{BudgetedRequest, RequestBudget};
///
/// let mut request = BudgetedRequest::new(RequestBudget::from_millis(60_000));
/// let base = request.run_step("create_box", |_deadline| Ok::<u64, String>(7)).unwrap();
/// let moved = request.run_step("translate_solid", |_deadline| Ok::<u64, String>(8)).unwrap();
///
/// // Do not propagate a step failure with `?`: that would throw the ledger away. The request
/// // records the failure itself, and `finish()` still returns the steps that completed.
/// let failed = request.run_step("apply_chamfer", |_deadline| {
///     Err::<u64, String>("chamfer failed: distance does not fit".into())
/// });
/// assert!(failed.is_err());
///
/// let outcome = request.finish();
/// assert_eq!(outcome.completed_handles(), vec![base, moved]);
/// assert!(outcome.error().unwrap().contains("chamfer failed"));
/// assert!(!outcome.timed_out);
/// ```
///
/// The type is not tied to a particular backend: it only records `u64` handles, so `OcctKernel`
/// (its own handle namespace) and `AutoKernel` (the product namespace) both use it unchanged.
#[derive(Debug)]
pub struct BudgetedRequest {
    budget: RequestBudget,
    completed: Vec<CompletedStep>,
    error: Option<String>,
    timed_out: bool,
    cancelled: bool,
}

impl BudgetedRequest {
    /// Starts a request under `budget`.
    pub fn new(budget: RequestBudget) -> Self {
        Self {
            budget,
            completed: Vec::new(),
            error: None,
            timed_out: false,
            cancelled: false,
        }
    }

    /// The request budget.
    pub fn budget(&self) -> RequestBudget {
        self.budget
    }

    /// Time left before the deadline.
    pub fn remaining(&self) -> Duration {
        self.budget.remaining()
    }

    /// True when the request may not start any more work: its deadline passed or it was cancelled.
    pub fn expired(&self) -> bool {
        self.cancelled || self.budget.expired()
    }

    /// The steps that completed so far.
    pub fn completed(&self) -> &[CompletedStep] {
        &self.completed
    }

    /// The error that ended the request, if it already ended.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Cancels the request (R03 "取消"). A supervisor signals this when the client goes away or a
    /// newer request supersedes this one; the next [`Self::run_step`] refuses to start work and
    /// [`Self::finish`] reports the partial results plus [`REQUEST_CANCELLED_PREFIX`].
    pub fn cancel(&mut self) {
        self.cancelled = true;
    }

    /// Runs one planned step under the request budget.
    ///
    /// `op` receives the absolute request deadline as `Some(instant)` so it can pass it to a
    /// deadline-aware kernel call. It must return the handle of the step's result.
    ///
    /// * Before the step: a request that already ended (failed/over budget/cancelled) refuses.
    /// * After the step: the result is recorded; if the deadline has passed the request ends with
    ///   an explicit timeout error, but the step's own `Ok(handle)` is returned — the work really
    ///   did complete and the partial ledger keeps it.
    /// * A step `Err` ends the request with that error; completed steps are kept.
    pub fn run_step(
        &mut self,
        feature: &str,
        op: impl FnOnce(Option<Instant>) -> Result<u64, String>,
    ) -> Result<u64, String> {
        if let Some(error) = &self.error {
            return Err(format!(
                "{feature}: the request already ended and cannot start more work: {error}"
            ));
        }
        if self.expired() {
            let message = self.stop_message(&format!("before step '{feature}' started"));
            self.error = Some(message.clone());
            self.timed_out = !self.cancelled;
            return Err(message);
        }

        let started = Instant::now();
        match op(Some(self.budget.deadline())) {
            Ok(handle) => {
                let elapsed = started.elapsed();
                self.completed.push(CompletedStep {
                    index: self.completed.len(),
                    feature: feature.to_string(),
                    handle,
                    elapsed,
                });
                if self.expired() {
                    let message = self.stop_message(&format!(
                        "after step '{feature}' completed in {:.3} ms; {} completed step(s) are kept \
                         as partial results",
                        elapsed.as_secs_f64() * 1_000.0,
                        self.completed.len()
                    ));
                    self.error = Some(message);
                    self.timed_out = !self.cancelled;
                }
                Ok(handle)
            }
            Err(error) => {
                // A step may report its own budget refusal (the deadline-aware kernel call checks
                // the same deadline); classify both cases as a timeout.
                if self.expired() || error.contains(BUDGET_EXCEEDED_PREFIX) {
                    self.timed_out = !self.cancelled;
                }
                self.error = Some(error.clone());
                Err(error)
            }
        }
    }

    /// Ends the request and returns the partial results plus the explicit reason (R02/R03).
    ///
    /// `error` is `None` only when every step the caller ran succeeded and the request never ran
    /// out of budget.
    pub fn finish(self) -> RequestOutcome {
        RequestOutcome {
            completed: self.completed,
            error: self.error,
            timed_out: self.timed_out,
            cancelled: self.cancelled,
        }
    }

    fn stop_message(&self, when: &str) -> String {
        if self.cancelled {
            format!(
                "{REQUEST_CANCELLED_PREFIX}: the request was cancelled {when}; {} completed step(s) \
                 are kept as partial results (R03)",
                self.completed.len()
            )
        } else {
            format!(
                "{BUDGET_EXCEEDED_PREFIX}: the request's {} ms wall-clock budget ran out {when}; the \
                 request is stopped instead of continuing to burn request time (R03)",
                self.budget.limit().as_micros() as f64 / 1_000.0
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok_step(handle: u64) -> impl FnOnce(Option<Instant>) -> Result<u64, String> {
        move |_deadline| Ok(handle)
    }

    #[test]
    fn a_successful_request_is_ok_and_keeps_order() {
        let mut request = BudgetedRequest::new(RequestBudget::from_millis(60_000));
        assert_eq!(request.run_step("create_box", ok_step(7)).unwrap(), 7);
        assert_eq!(request.run_step("apply_fillet", ok_step(8)).unwrap(), 8);
        let outcome = request.finish();
        assert!(outcome.is_ok(), "unexpected error: {:?}", outcome.error());
        assert_eq!(outcome.completed_handles(), vec![7, 8]);
        assert_eq!(outcome.last_handle(), Some(8));
        assert!(!outcome.timed_out);
        assert!(!outcome.cancelled);
    }

    #[test]
    fn a_failed_step_keeps_the_completed_steps() {
        let mut request = BudgetedRequest::new(RequestBudget::from_millis(60_000));
        request.run_step("create_box", ok_step(11)).unwrap();
        let error = request
            .run_step(
                "apply_chamfer",
                |_deadline| Err("chamfer failed: too large".to_string()),
            )
            .unwrap_err();
        assert!(error.contains("too large"));
        let outcome = request.finish();
        assert_eq!(
            outcome.completed_handles(),
            vec![11],
            "R02: completed steps must survive"
        );
        assert!(outcome.error().unwrap().contains("too large"));
        assert!(!outcome.timed_out);
    }

    #[test]
    fn an_expired_deadline_refuses_the_next_step_and_keeps_partial_results() {
        // A deadline that is already in the past: nothing may start.
        let mut request = BudgetedRequest::new(RequestBudget::with_deadline(Instant::now() - Duration::from_millis(1)));
        let error = request.run_step("create_box", ok_step(1)).unwrap_err();
        assert!(error.contains(BUDGET_EXCEEDED_PREFIX), "got: {error}");
        let outcome = request.finish();
        assert!(outcome.completed.is_empty());
        assert!(outcome.timed_out);
        assert!(outcome.error().unwrap().contains(BUDGET_EXCEEDED_PREFIX));
    }

    #[test]
    fn an_overrunning_step_ends_the_request_with_a_timeout() {
        let mut request = BudgetedRequest::new(RequestBudget::from_millis(30));
        request.run_step("create_box", ok_step(3)).unwrap();
        let deadline = request.budget().deadline();
        // The step itself burns past the deadline: the overrun is real wall-clock time and it
        // happens *inside* the step, exactly like a long OCCT feature.
        let h = request
            .run_step("overrunning_feature", |_deadline| {
                while Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(1));
                }
                Ok(4)
            })
            .unwrap();
        assert_eq!(
            h, 4,
            "a step that completed before being noticed still returns its result"
        );
        let refused = request.run_step("later_feature", ok_step(5)).unwrap_err();
        assert!(refused.contains(BUDGET_EXCEEDED_PREFIX), "got: {refused}");
        let outcome = request.finish();
        assert!(outcome.timed_out);
        assert_eq!(outcome.completed_handles(), vec![3, 4]);
        assert!(outcome.error().unwrap().contains("partial results"));
    }

    #[test]
    fn a_cancelled_request_stops_before_the_next_step() {
        let mut request = BudgetedRequest::new(RequestBudget::from_millis(60_000));
        request.run_step("create_box", ok_step(21)).unwrap();
        request.cancel();
        let error = request.run_step("apply_fillet", ok_step(22)).unwrap_err();
        assert!(error.contains(REQUEST_CANCELLED_PREFIX), "got: {error}");
        let outcome = request.finish();
        assert!(outcome.cancelled);
        assert_eq!(outcome.completed_handles(), vec![21]);
    }

    #[test]
    fn a_steps_own_budget_refusal_is_classified_as_a_timeout() {
        let mut request = BudgetedRequest::new(RequestBudget::from_millis(60_000));
        request
            .run_step("apply_fillet", |_deadline| {
                Err(format!("apply_fillet: {BUDGET_EXCEEDED_PREFIX}: deadline passed"))
            })
            .unwrap_err();
        let outcome = request.finish();
        assert!(
            outcome.timed_out,
            "a kernel budget refusal must be classified as a timeout"
        );
    }

    #[test]
    fn request_budget_remaining_shrinks_and_expires() {
        let budget = RequestBudget::from_millis(60_000);
        assert!(!budget.expired());
        assert!(budget.remaining() <= Duration::from_millis(60_000));
        let expired = RequestBudget::with_deadline(Instant::now() - Duration::from_millis(5));
        assert!(expired.expired());
        assert_eq!(expired.remaining(), Duration::ZERO);
    }
}
