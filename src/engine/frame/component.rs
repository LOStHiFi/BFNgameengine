use std::any::Any;
use std::cell::RefCell;
use std::sync::Arc;

pub struct MetaData {
    pub id: u32,
    pub singleton: bool,
}

pub struct Component {
    meta_data: Arc<MetaData>,
    operate: Arc<dyn ComponentOperate>,
}

pub trait ComponentOperate {
    fn read(&self) -> Box<dyn Any>;
    fn write(&self, _: Box<dyn Any>);
}

pub trait ComponentManager {
    type T;
    fn traversal(&self, operate: fn(usize, &Self::T));
    fn write(&self, index: usize, operate: fn(&Self::T) -> Self::T);
    fn add(&self, data: Self::T);
    fn delete(&self, index: usize);
    fn execute(&mut self);
}

pub struct Manager<T> {
    data: Vec<T>,
    write: RefCell<Vec<(usize, T)>>,
    add: RefCell<Vec<T>>,
    delete: RefCell<Vec<usize>>,
}

impl<T> Manager<T> {
    pub(crate) fn new() -> Manager<T> {
        Manager {
            data: vec![],
            write: RefCell::new(vec![]),
            add: RefCell::new(vec![]),
            delete: RefCell::new(vec![]),
        }
    }
}

impl<T> ComponentManager for Manager<T> {
    type T = T;

    fn traversal(&self, operation: fn(usize, &T)) {
        for (index, value) in self.data.iter().enumerate() {
            operation(index, value);
        }
    }

    fn write(&self, index: usize, operate: fn(&T) -> T) {
        if let Some(old_data) = self.data.get(index) {
            let new_data = operate(old_data);
            self.write.borrow_mut().push((index, new_data));
        }
    }

    fn add(&self, data: T) {
        self.add.borrow_mut().push(data);
    }

    fn delete(&self, index: usize) {
        self.delete.borrow_mut().push(index);
    }

    fn execute(&mut self) {
        let writes = std::mem::take(&mut *self.write.borrow_mut());
        for (index, new_data) in writes {
            if let Some(slot) = self.data.get_mut(index) {
                *slot = new_data;
            }
        }

        let mut additions = std::mem::take(&mut *self.add.borrow_mut());
        let mut deletions = std::mem::take(&mut *self.delete.borrow_mut());
        deletions.sort_unstable_by(|a, b| b.cmp(a));
        deletions.dedup();

        // Reuse deleted slots for pending additions first. Any remaining
        // deletions are removed from the back so earlier indices stay valid.
        while !additions.is_empty() && !deletions.is_empty() {
            let index = deletions.pop().expect("deletions is not empty");
            if let Some(slot) = self.data.get_mut(index) {
                *slot = additions.remove(0);
            }
        }

        for index in deletions {
            if index < self.data.len() {
                self.data.remove(index);
            }
        }

        self.data.append(&mut additions);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queued_changes_are_applied_on_execute() {
        let mut manager = Manager::new();
        manager.add(1);
        manager.add(2);
        manager.execute();
        assert_eq!(manager.data, vec![1, 2]);

        manager.write(0, |value| value + 10);
        manager.delete(1);
        manager.add(3);
        manager.execute();
        assert_eq!(manager.data, vec![11, 3]);

        manager.delete(0);
        manager.execute();
        assert_eq!(manager.data, vec![3]);
    }
}
