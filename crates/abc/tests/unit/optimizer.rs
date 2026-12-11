//! `OptimizeConfig` flag tests (moved from `crates/abc/src/optimizer.rs`):
//! the optimizer stays off and passes bytes through.

use abc::OptimizeConfig;

#[test]
fn disabled_is_identity() {
    let cfg = OptimizeConfig::default();
    assert!(!cfg.enabled);
    assert_eq!(cfg.optimize(&[1, 2, 3]).unwrap(), vec![1, 2, 3]);
}

#[test]
fn enabled_errors_loudly() {
    let cfg = OptimizeConfig { enabled: true };
    assert!(cfg.optimize(&[1, 2, 3]).is_err());
}

#[test]
fn mxmlc_flag_wiring_stays_off_but_records_request() {
    let (cfg, requested) = OptimizeConfig::from_mxmlc_flag(true);
    assert!(requested);
    assert!(!cfg.enabled);
    assert_eq!(cfg.optimize(&[9]).unwrap(), vec![9]);
    let (cfg, requested) = OptimizeConfig::from_mxmlc_flag(false);
    assert!(!requested);
    assert!(!cfg.enabled);
}
