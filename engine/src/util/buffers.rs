use std::ops::DerefMut;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::TryLockError;

pub struct WouldBlock;

/// "thread safe" "double buffer" "implementation"
#[derive(Clone)]
pub struct DoubleBuffer<T> {
    pub active: Arc<Mutex<T>>,
    pub inactive: Arc<Mutex<T>>,
}

impl<T> DoubleBuffer<T> {
    pub fn swap(&self) {
        let mut active = self.active.lock().unwrap();
        let mut inactive = self.inactive.lock().unwrap();

        std::mem::swap(active.deref_mut(), inactive.deref_mut());
    }   

    pub fn try_swap(&self) -> Result<(), WouldBlock> {
        let mut active = self.active.try_lock().map_err(|err| match err {
            TryLockError::Poisoned(e) => panic!("poisoned lock: {:?}", e),
            TryLockError::WouldBlock => WouldBlock
        })?;

        let mut inactive = self.inactive.try_lock().map_err(|err| match err {
            TryLockError::Poisoned(e) => panic!("poisoned lock: {:?}", e),
            TryLockError::WouldBlock => WouldBlock
        })?;

        std::mem::swap(active.deref_mut(), inactive.deref_mut());

        return Ok(());
    }
}

/// "thread safe" "triple buffer" "implementation"
#[derive(Clone)]
pub struct TripleBuffer<T> {
    pub active: Arc<Mutex<T>>,
    pub inactive: Arc<Mutex<T>>,
    /// MUAHUAHUAHUA
    pub ininactive: Arc<Mutex<T>>,
}

impl<T> TripleBuffer<T> {
    pub fn swap(&self) {
        let mut active = self.active.lock().unwrap();
        let mut inactive = self.inactive.lock().unwrap();
        let mut ininactive = self.ininactive.lock().unwrap();

        std::mem::swap(active.deref_mut(), inactive.deref_mut());
        std::mem::swap(inactive.deref_mut(), ininactive.deref_mut());
    }

    pub fn try_swap(&self) -> Result<(), WouldBlock> {
        let mut active = self.active.try_lock().map_err(|err| match err {
            TryLockError::Poisoned(e) => panic!("poisoned lock: {:?}", e),
            TryLockError::WouldBlock => WouldBlock
        })?;

        let mut inactive = self.inactive.try_lock().map_err(|err| match err {
            TryLockError::Poisoned(e) => panic!("poisoned lock: {:?}", e),
            TryLockError::WouldBlock => WouldBlock
        })?;

        let mut ininactive = self.ininactive.try_lock().map_err(|err| match err {
            TryLockError::Poisoned(e) => panic!("poisoned lock: {:?}", e),
            TryLockError::WouldBlock => WouldBlock
        })?;

        std::mem::swap(active.deref_mut(), inactive.deref_mut());
        std::mem::swap(inactive.deref_mut(), ininactive.deref_mut());

        return Ok(());
    }
}