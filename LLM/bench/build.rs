// ------------------------=
// FUNC: main
// DESC: Use the same native CPU math kernels as the InfinityOS Hermes harness.
// ------------------=
fn main() {
    let mut build = cc::Build::new();
    for name in ["cpu_math.c", "bonsai_math.c"] {
        let path = format!("../../kernel/runtime/ai/qwen/{name}");
        println!("cargo:rerun-if-changed={path}");
        build.file(path);
    }
    build
        .opt_level(3)
        .flag_if_supported("-ffp-contract=off")
        .compile("ariaes_bench_math");
}
