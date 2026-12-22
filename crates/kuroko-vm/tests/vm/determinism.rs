use kuroko_vm::{SaveInfo, Vm};

use crate::{RICH, go_on, vm};

/// Everything a run puts out, as JSON.
fn record(seed: u64) -> String {
    let mut vm = vm(RICH);
    let mut out = String::new();
    let mut random = seed;
    for step in 0..120 {
        random = random
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let pick = (random >> 33) as usize;
        let transition = match pick % 7 {
            0 if vm.view().rollback > 0 => vm.rollback(pick % 5 + 1),
            _ if vm.ending().is_some() => vm.start(),
            _ => go_on(&mut vm, pick / 7),
        };
        out.push_str(&serde_json::to_string(&transition.expect("the command fits")).unwrap());
        out.push_str(&serde_json::to_string(&vm.snapshot()).unwrap());
        let info = SaveInfo {
            timestamp_ms: step,
            thumbnail: None,
        };
        if let Ok(slot) = vm.save(info) {
            out.push_str(&serde_json::to_string(&slot).unwrap());
        }
        out.push_str(&serde_json::to_string(vm.persistent()).unwrap());
    }
    out
}

#[test]
fn equal_inputs_give_byte_identical_outputs() {
    for seed in 0..20 {
        assert!(record(seed) == record(seed), "seed {seed}");
    }
    assert!(
        record(1) != record(2),
        "the seeds do lead to different runs"
    );
}

#[test]
fn a_clone_goes_on_equally() {
    let mut one = vm(RICH);
    for _ in 0..4 {
        go_on(&mut one, 0).unwrap();
    }
    let mut two: Vm = one.clone();
    for _ in 0..4 {
        assert_eq!(go_on(&mut one, 1).unwrap(), go_on(&mut two, 1).unwrap());
    }
}
