//! Bounded recovery of model-only failures; never repeats host executor work.
use super::*;

pub(super) fn retry_empty_response<T>(
    initial_user_input: bool,
    emitted: &AtomicBool,
    cancelled: &AtomicBool,
    mut attempt: impl FnMut(bool) -> Result<T, CoreError>,
) -> Result<T, CoreError> {
    let result = attempt(false);
    if initial_user_input
        && !emitted.load(Ordering::Acquire)
        && !cancelled.load(Ordering::Acquire)
        && matches!(&result, Err(CoreError::BackendFailure(code)) if code == "response-empty")
    {
        log::warn!("[Omnix][recovery] retrying empty initial model response once; no output or tool results replayed");
        return attempt(true);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retries_once_only_before_output_and_without_tool_results() {
        for (initial, emitted, expected) in [(true, false, 2), (false, false, 1), (true, true, 1)] {
            let mut resets = vec![];
            let result: Result<(), _> = retry_empty_response(
                initial,
                &AtomicBool::new(emitted),
                &AtomicBool::new(false),
                |reset| {
                    resets.push(reset);
                    Err(failure("response-empty"))
                },
            );
            assert_eq!(result, Err(failure("response-empty")));
            assert_eq!(resets.len(), expected);
            assert!(!resets[0]);
            if expected == 2 {
                assert!(resets[1]);
            }
        }
    }

    #[test]
    fn successful_retry_is_returned_without_third_attempt() {
        let mut calls = 0;
        let result = retry_empty_response(
            true,
            &AtomicBool::new(false),
            &AtomicBool::new(false),
            |reset| {
                calls += 1;
                if reset {
                    Ok("answer")
                } else {
                    Err(failure("response-empty"))
                }
            },
        );
        assert_eq!(result, Ok("answer"));
        assert_eq!(calls, 2);
    }

    #[test]
    fn other_errors_and_partial_delivery_are_not_retried() {
        for error in [
            failure("generation-cancelled"),
            failure("response-json"),
            failure("stream-generation-failed: network"),
        ] {
            let mut calls = 0;
            let _: Result<(), _> = retry_empty_response(
                true,
                &AtomicBool::new(false),
                &AtomicBool::new(false),
                |_| {
                    calls += 1;
                    Err(error.clone())
                },
            );
            assert_eq!(calls, 1);
        }
        let emitted = AtomicBool::new(false);
        let mut calls = 0;
        let _: Result<(), _> =
            retry_empty_response(true, &emitted, &AtomicBool::new(false), |_| {
                calls += 1;
                emitted.store(true, Ordering::Release);
                Err(failure("response-empty"))
            });
        assert_eq!(calls, 1);
    }

    #[test]
    fn cancellation_after_empty_generation_prevents_retry() {
        let cancelled = AtomicBool::new(false);
        let mut calls = 0;
        let _: Result<(), _> =
            retry_empty_response(true, &AtomicBool::new(false), &cancelled, |_| {
                calls += 1;
                cancelled.store(true, Ordering::Release);
                Err(failure("response-empty"))
            });
        assert_eq!(calls, 1);
    }
}
