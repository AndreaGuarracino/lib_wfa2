// The bindings in src/bindings_wfa.rs must match the vendored WFA2-lib headers.
// The C compiler reports sizeof/offsetof from WFA2-lib/; a stale field
// (e.g. a WFA2-lib bump without regenerating) shifts later offsets and fails here.
use lib_wfa2::affine_wavefront::{Distance, MemoryMode};
use lib_wfa2::bindings::wfa;
use std::{env, mem, path::Path, process::Command};

macro_rules! layout {
    ($($ty:ident { $($f:ident $(= $cf:literal)?),* })*) => {{
        let (mut c, mut rust) = (String::new(), Vec::new());
        $(
            c += &format!("printf(\"{0} %zu\\n\", sizeof({0}));\n", stringify!($ty));
            rust.push(format!("{} {}", stringify!($ty), mem::size_of::<wfa::$ty>()));
            $(
                let cf = [$($cf,)? stringify!($f)][0];
                c += &format!("printf(\"{0}.{1} %zu\\n\", offsetof({0}, {1}));\n", stringify!($ty), cf);
                rust.push(format!("{}.{} {}", stringify!($ty), cf, mem::offset_of!(wfa::$ty, $f)));
            )*
        )*
        (c, rust)
    }};
}

#[test]
fn bindings_match_c_headers() {
    let (body, rust) = layout! {
        wavefront_aligner_attr_t { distance_metric, alignment_scope, alignment_form, linear_penalties, affine_penalties, affine2p_penalties, heuristic, memory_mode, mm_allocator, plot, system }
        wavefront_heuristic_t { strategy, steps_between_cutoffs, min_k, max_k, min_wavefront_length, max_distance_threshold, xdrop, zdrop, steps_wait, max_sw_score, max_wf_score, max_sw_score_offset, max_sw_score_k, zdrop_last_score }
        wavefront_aligner_t { align_mode, align_mode_tag, align_status, sequences, alignment_scope, alignment_form, penalties, heuristic, memory_mode, singletrack, wf_components, component_begin, component_end, alignment_end_pos, bialigner, cigar, mm_allocator_own, mm_allocator, wavefront_slab, plot, system }
        wavefront_components_t { memory_modular, bt_piggyback, num_wavefronts, max_score_scope, historic_max_hi, historic_min_lo, mwavefronts, bt_buffer, mm_allocator }
        cigar_t { operations, max_operations, begin_offset, end_offset, score, end_v, end_h, has_misms, cigar_buffer, cigar_length }
        linear_penalties_t { match_ = "match", mismatch, indel }
        affine_penalties_t { match_ = "match", mismatch, gap_opening, gap_extension }
        affine2p_penalties_t { match_ = "match", mismatch, gap_opening1, gap_extension1, gap_opening2, gap_extension2 }
        alignment_system_t { max_alignment_steps, probe_interval_global, probe_interval_compact, max_partial_compacts, max_memory_compact, max_memory_resident, max_memory_abort, verbose, check_alignment_correct, timer, max_num_threads, min_offsets_per_thread }
    };
    let src = format!("#include <stdio.h>\n#include <stddef.h>\n#include \"wavefront/wavefront_aligner.h\"\nint main(void) {{\n{body}return 0;\n}}\n");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let (c_file, exe) = (dir.join("layout.c"), dir.join("layout"));
    std::fs::write(&c_file, src).unwrap();
    let cc = env::var("CC").unwrap_or_else(|_| "cc".into());
    let wfa = Path::new(env!("CARGO_MANIFEST_DIR")).join("WFA2-lib");
    let out = Command::new(&cc).arg("-I").arg(&wfa).arg(&c_file).arg("-o").arg(&exe).output()
        .unwrap_or_else(|e| panic!("cannot run C compiler '{cc}': {e}"));
    assert!(out.status.success(), "C compile failed:\n{}", String::from_utf8_lossy(&out.stderr));
    let out = Command::new(&exe).output().unwrap();
    assert!(out.status.success());
    let c: Vec<String> = String::from_utf8(out.stdout).unwrap().lines().map(String::from).collect();
    let diff: Vec<String> = c.iter().zip(&rust).filter(|(c, r)| c != r).map(|(c, r)| format!("C: {c}, Rust: {r}")).collect();
    assert_eq!(c.len(), rust.len());
    assert!(diff.is_empty(), "bindings differ from WFA2-lib headers; regenerate src/bindings_wfa.rs:\n{}", diff.join("\n"));
}

// The memory mode requested from Rust is the one WFA2-lib uses:
// Medium/Low enable piggyback backtrace, Ultralow allocates the BiWFA aligner.
#[test]
fn memory_mode_reaches_c() {
    for mode in [MemoryMode::High, MemoryMode::Medium, MemoryMode::Low, MemoryMode::Ultralow] {
        let mut al = Distance::Edit.create_aligner(None, Some(&mode));
        let a = unsafe { &*al.aligner_mut() };
        let want = mode.to_wfa_value();
        assert_eq!(a.memory_mode, want, "aligner memory_mode");
        let piggyback = matches!(mode, MemoryMode::Medium | MemoryMode::Low);
        assert_eq!(a.wf_components.bt_piggyback, piggyback, "bt_piggyback for mode {want}");
        assert_eq!(!a.bialigner.is_null(), matches!(mode, MemoryMode::Ultralow), "bialigner for mode {want}");
    }
}
