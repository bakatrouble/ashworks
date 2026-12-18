//! Live-depth guard wrappers for recursive productions (split from
//! `tokens` for the layout cap).

use super::error::SpikeError;
use super::tokens::{BP, SpikeExtra};
use chumsky::prelude::*;

/// Wrap a recursive parser handle with the live-depth guard: entry
/// increments the shared depth (clean `input nested too deeply` error
/// past `MAX_PARSE_DEPTH`), exit decrements it; checkpoints restore
/// the count on rewind, so failed alternatives do not leak depth.
pub(crate) fn guarded<'a, O: 'a>(inner: BP<'a, O>) -> BP<'a, O> {
    let push = empty::<_, SpikeExtra>().try_map_with(|(), extra| {
        let span = extra.span();
        let state = &mut *extra.state();
        if state.depth_aborting {
            return Err(SpikeError::text(
                span,
                "Syntax error: input nested too deeply.".to_string(),
            ));
        }
        state.depth += 1;
        if state.depth > crate::parser::chumsky::tokens::MAX_PARSE_DEPTH {
            state.depth -= 1;
            state.depth_trips += 1;
            state.depth_aborting = true;
            state.depth_trip_at = span.start;
            Err(SpikeError::text(
                span,
                "Syntax error: input nested too deeply.".to_string(),
            ))
        } else {
            Ok(())
        }
    });
    let pop = empty::<_, SpikeExtra>().try_map_with(|(), extra| {
        let depth = &mut extra.state().depth;
        *depth = depth.saturating_sub(1);
        Ok(())
    });
    push.ignore_then(inner).then_ignore(pop).boxed()
}

/// Bound recursive statement dispatch independently of expression/type
/// depth. Only actual blocks contribute to the handwritten depth limit.
pub(crate) fn guarded_stmt<'a, O: 'a>(inner: BP<'a, O>) -> BP<'a, O> {
    let push = empty::<_, SpikeExtra>().try_map_with(|(), extra| {
        let span = extra.span();
        let state = &mut *extra.state();
        if state.depth_aborting
            || state.stmt_depth >= crate::parser::chumsky::tokens::MAX_PARSE_DEPTH
        {
            if !state.depth_aborting {
                state.depth_trips += 1;
                state.depth_trip_at = span.start;
                state.depth_aborting = true;
            }
            return Err(SpikeError::text(
                span,
                "Syntax error: input nested too deeply.".to_string(),
            ));
        }
        state.stmt_depth += 1;
        Ok(())
    });
    let pop = empty::<_, SpikeExtra>().try_map_with(|(), extra| {
        extra.state().stmt_depth = extra.state().stmt_depth.saturating_sub(1);
        Ok(())
    });
    push.ignore_then(inner).then_ignore(pop).boxed()
}
