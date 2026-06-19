use std::cell::UnsafeCell;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Target {
    Node(usize),
    Edge(usize),
}

pub struct Graph<T> {
    nodes: UnsafeCell<Vec<T>>,
    edges: UnsafeCell<Vec<()>>,
    adjacency_index: UnsafeCell<Vec<(usize, usize)>>,
    adjacency: UnsafeCell<Vec<Target>>,
}

unsafe impl<T: Send> Send for Graph<T> {}
unsafe impl<T: Sync> Sync for Graph<T> {}

impl<T> Graph<T> {
    pub fn new() -> Self {
        Graph {
            nodes: UnsafeCell::new(Vec::new()),
            edges: UnsafeCell::new(Vec::new()),
            adjacency_index: UnsafeCell::new(Vec::new()),
            adjacency: UnsafeCell::new(Vec::new()),
        }
    }

    pub fn add_node(&self, data: T) -> usize {
        let nodes = unsafe { &mut *self.nodes.get() };
        let idx = nodes.len();
        nodes.push(data);
        unsafe { &mut *self.adjacency_index.get() }.push((0, 0));
        idx
    }

    pub fn add_edge(&self, mut targets: Vec<Target>) -> usize {
        targets.sort();

        unsafe {
            let edges = &mut *self.edges.get();
            let adjacency = &mut *self.adjacency.get();
            let adjacency_index = &mut *self.adjacency_index.get();

            let idx = edges.len();
            let start = adjacency.len();
            adjacency.append(&mut targets);
            let end = adjacency.len();

            edges.push(());
            adjacency_index.push((start, end));
            idx
        }
    }


    fn global_index_node(&self, id: usize) -> usize {
        id
    }

    fn global_index_edge(&self, id: usize) -> usize {
        unsafe {
            let len = (*self.nodes.get()).len();
            len + id
        }
    }


    pub fn get_targets(&self, target: Target) -> &[Target] {
        let idx = match target {
            Target::Node(n) => self.global_index_node(n),
            Target::Edge(e) => self.global_index_edge(e),
        };
        let (start, end) = unsafe { (&(*self.adjacency_index.get()))[idx] };
        unsafe { &(&(*self.adjacency.get()))[start..end] }
    }

    #[inline(always)]
    pub fn has_connection(&self, from: Target, to: Target) -> bool {
        let slice = self.get_targets(from);
        if slice.len() <= 16 {
            slice.iter().any(|&x| x == to)
        } else {
            slice.binary_search(&to).is_ok()
        }
    }

    pub fn add_connection(&self, from: Target, to: Target) {
        let idx = match from {
            Target::Node(n) => self.global_index_node(n),
            Target::Edge(e) => self.global_index_edge(e),
        };
        let (start, end) = unsafe { (&(*self.adjacency_index.get()))[idx] };
        let mut new_targets = unsafe { (&(*self.adjacency.get()))[start..end].to_vec() };
        new_targets.push(to);
        new_targets.sort();
        new_targets.dedup();
        let adjacency = unsafe { &mut *self.adjacency.get() };
        let new_start = adjacency.len();
        adjacency.extend_from_slice(&new_targets);
        let new_end = adjacency.len();
        unsafe { 
            (&mut (*self.adjacency_index.get()))[idx] = (new_start, new_end);
        }
    }

    pub fn nodes(&self) -> impl Iterator<Item = &T> {
        let nodes = unsafe { &*self.nodes.get() };
        nodes.iter()
    }
    
    pub fn nodes_slice(&self) -> &[T] {
        unsafe { &*self.nodes.get() }
    }
}
