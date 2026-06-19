use criterion::{black_box, criterion_group, criterion_main, Criterion};
use engine::lua::full_moon_utils::instrument::instrument_functions;

fn create_test_code(repetitions: usize) -> String {
    let complex = "function outer()\n    local x = 10\n    repeat\n        x = x - 1\n        if x == 5 then\n            for i=1,3 do print(i) end\n        end\n    until x <= 0\nend";
    
    std::iter::repeat(complex)
        .take(repetitions)
        .collect::<Vec<_>>()
        .join("\n")
}

fn criterion_benchmark(c: &mut Criterion) {
    let small_code = create_test_code(10);
    let medium_code = create_test_code(100);
    let large_code = create_test_code(1000);
    c.bench_function("instrument_small", |b| {
        b.iter(|| instrument_functions(black_box(&small_code)).unwrap())
    });
    
    c.bench_function("instrument_medium", |b| {
        b.iter(|| instrument_functions(black_box(&medium_code)).unwrap())
    });
    
    c.bench_function("instrument_large", |b| {
        b.iter(|| instrument_functions(black_box(&large_code)).unwrap())
    });
}

criterion_group!(benches, criterion_benchmark);
criterion_main!(benches);
