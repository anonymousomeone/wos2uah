use criterion::{black_box, criterion_group, criterion_main, Criterion};
use engine::util::graph::{Graph, Target};

fn bench_graph(c: &mut Criterion) {
    c.bench_function("add_nodes", |b| {
        b.iter(|| {
            let g = Graph::new();
            for i in 0..1000 {
                g.add_node(black_box(i));
            }
        })
    });

    c.bench_function("add_edges", |b| {
        b.iter(|| {
            let g = Graph::new();
            let n1 = g.add_node(1);
            let n2 = g.add_node(2);
            for _ in 0..1000 {
                g.add_edge(vec![Target::Node(n1), Target::Node(n2)]);
            }
        })
    });
}

fn bench_has_connection(c: &mut Criterion) {
    let sizes = [2, 4, 8, 16, 32, 64, 128];

    for &size in &sizes {
        let name = format!("has_connection/{}", size);
        c.bench_function(&name, |b| {
            let g = Graph::new();
            let nodes: Vec<_> = (0..size).map(|i| g.add_node(i)).collect();
            let e = g.add_edge(nodes.iter().map(|&n| Target::Node(n)).collect());

            let target = Target::Node(nodes[size - 1]);

            b.iter(|| {
                black_box(g.has_connection(Target::Edge(e), target))
            })
        });
    }
}

criterion_group!(benches, bench_graph, bench_has_connection);
criterion_main!(benches);
