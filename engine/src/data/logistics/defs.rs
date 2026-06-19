use super::types::Container;
use crate::data::parts::types::Filter;
use std::sync::atomic::Ordering;

impl Container {
    pub fn push(&self, amount: u32, filter: &Filter) -> u32 {
        let my_filter = &self.filter;
        if !filter.is_subset_of(my_filter) {
            return 0;
        }
        if amount == 0 {
            return 0;
        }
        loop {
            let current = self.amount.load(Ordering::Acquire);
            if current >= self.capacity {
                return 0;
            }
            let free = self.capacity - current;
            let to_add = amount.min(free);
            match self.amount.compare_exchange(
                current,
                current + to_add,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return to_add,
                Err(_) => continue,
            }
        }
    }

    pub fn pull(&self, amount: u32, filter: &Filter) -> u32 {
        let my_filter = &self.filter;
        if !filter.is_subset_of(my_filter) {
            return 0;
        }
        if amount == 0 {
            return 0;
        }
        loop {
            let current = self.amount.load(Ordering::Acquire);
            if current == 0 {
                return 0;
            }
            let to_take = amount.min(current);
            match self.amount.compare_exchange(
                current,
                current - to_take,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return to_take,
                Err(_) => continue,
            }
        }
    }
}
