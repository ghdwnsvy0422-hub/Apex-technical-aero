#[cfg(not(target_arch = "wasm32"))]
pub use std::{fs, thread, time};

#[cfg(not(target_arch = "wasm32"))]
pub fn ask(_: &[String]) {}

#[cfg(not(target_arch = "wasm32"))]
pub fn again(_: bool) {}

#[cfg(not(target_arch = "wasm32"))]
pub fn has_touch() -> bool {
    false
}

#[cfg(target_arch = "wasm32")]
pub use browser::{again, ask, fs, has_touch, pending, thread, time, turn};

#[cfg(target_arch = "wasm32")]
mod browser {
    use std::cell::RefCell;
    use std::collections::VecDeque;

    thread_local! {
        static QUEUE: RefCell<VecDeque<Box<dyn FnOnce()>>> = const { RefCell::new(VecDeque::new()) };
    }

    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        #[wasm_bindgen::prelude::wasm_bindgen(js_namespace = apexFiles, js_name = ask)]
        fn fetch(name: &str);
        #[wasm_bindgen::prelude::wasm_bindgen(js_namespace = apexFiles, js_name = waiting)]
        fn waiting() -> bool;
        #[wasm_bindgen::prelude::wasm_bindgen(js_namespace = apexFiles, js_name = settle)]
        fn settle();
        #[wasm_bindgen::prelude::wasm_bindgen(js_namespace = apexFiles, js_name = again)]
        fn refetch(whole: bool);
        #[wasm_bindgen::prelude::wasm_bindgen(js_namespace = apexPage, js_name = touch)]
        fn touch() -> bool;
    }

    pub fn has_touch() -> bool {
        touch()
    }

    pub fn ask(names: &[String]) {
        names.iter().for_each(|name| fetch(name));
    }

    pub fn again(whole: bool) {
        refetch(whole);
    }

    pub fn turn() -> bool {
        if waiting() {
            return false;
        }
        let next = QUEUE.with(|queue| queue.borrow_mut().pop_front());
        next.map(|job| {
            job();
            settle();
        })
        .is_some()
    }

    pub fn pending() -> usize {
        QUEUE.with(|queue| queue.borrow().len())
    }

    pub mod time {
        pub use std::time::Duration;
        pub use web_time::{Instant, SystemTime, UNIX_EPOCH};
    }

    pub mod thread {
        use std::cell::{Cell, RefCell};
        use std::marker::PhantomData;
        use std::num::NonZeroUsize;
        use std::rc::Rc;
        use std::time::Duration;

        pub type Result<T> = std::thread::Result<T>;

        pub struct JoinHandle<T>(Rc<RefCell<Option<T>>>, Rc<Cell<bool>>);

        pub fn spawn<T: 'static>(job: impl FnOnce() -> T + 'static) -> JoinHandle<T> {
            let (made, done) = (Rc::new(RefCell::new(None)), Rc::new(Cell::new(false)));
            let (place, mark) = (made.clone(), done.clone());
            super::QUEUE.with(|queue| {
                queue.borrow_mut().push_back(Box::new(move || {
                    let found = job();
                    *place.borrow_mut() = Some(found);
                    mark.set(true);
                }))
            });
            JoinHandle(made, done)
        }

        impl<T> JoinHandle<T> {
            pub fn is_finished(&self) -> bool {
                self.1.get()
            }

            pub fn join(self) -> Result<T> {
                while !self.1.get() && super::turn() {}
                let made = self.0.borrow_mut().take();
                made.ok_or_else(|| Box::new("the job never ran") as _)
            }
        }

        pub struct Scope<'scope>(PhantomData<&'scope ()>);

        pub struct ScopedJoinHandle<'scope, T>(T, PhantomData<&'scope ()>);

        pub fn scope<'env, T>(job: impl FnOnce(&Scope<'env>) -> T) -> T {
            job(&Scope(PhantomData))
        }

        impl<'scope> Scope<'scope> {
            pub fn spawn<T>(&self, job: impl FnOnce() -> T) -> ScopedJoinHandle<'scope, T> {
                ScopedJoinHandle(job(), PhantomData)
            }
        }

        impl<T> ScopedJoinHandle<'_, T> {
            pub fn join(self) -> Result<T> {
                Ok(self.0)
            }
        }

        pub fn sleep(_: Duration) {}

        pub fn available_parallelism() -> std::io::Result<NonZeroUsize> {
            Ok(NonZeroUsize::MIN)
        }
    }

    pub mod fs {
        use std::io::{Error, ErrorKind, Result};
        use std::path::Path;
        use wasm_bindgen::prelude::*;

        #[wasm_bindgen]
        extern "C" {
            #[wasm_bindgen(js_namespace = apexFiles, js_name = read)]
            fn given(name: &str) -> Option<Vec<u8>>;
            #[wasm_bindgen(js_namespace = apexFiles, js_name = has)]
            fn held(name: &str) -> bool;
            #[wasm_bindgen(js_namespace = apexFiles, js_name = write)]
            fn keep(name: &str, data: &[u8]) -> bool;
            #[wasm_bindgen(js_namespace = apexFiles, js_name = remove)]
            fn forget(name: &str);
        }

        fn name(path: &Path) -> String {
            path.to_string_lossy().replace('\\', "/")
        }

        pub struct File;

        impl File {
            pub fn open(path: impl AsRef<Path>) -> Result<std::io::Cursor<Vec<u8>>> {
                read(path).map(std::io::Cursor::new)
            }
        }

        pub fn exists(path: impl AsRef<Path>) -> Result<bool> {
            Ok(held(&name(path.as_ref())))
        }

        pub fn read(path: impl AsRef<Path>) -> Result<Vec<u8>> {
            let data = given(&name(path.as_ref())).ok_or_else(|| Error::from(ErrorKind::NotFound))?;
            if !data.starts_with(&[0x1f, 0x8b]) {
                return Ok(data);
            }
            let size = data.last_chunk::<4>().map_or(0, |end| u32::from_le_bytes(*end) as usize);
            let mut whole = Vec::with_capacity(size);
            std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(&data[..]), &mut whole)?;
            Ok(whole)
        }

        pub fn read_to_string(path: impl AsRef<Path>) -> Result<String> {
            String::from_utf8(read(path)?).map_err(|error| Error::new(ErrorKind::InvalidData, error))
        }

        pub fn write(path: impl AsRef<Path>, data: impl AsRef<[u8]>) -> Result<()> {
            keep(&name(path.as_ref()), data.as_ref()).then_some(()).ok_or_else(|| Error::other("the browser has no room"))
        }

        pub fn remove_file(path: impl AsRef<Path>) -> Result<()> {
            forget(&name(path.as_ref()));
            Ok(())
        }

        pub fn copy(from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<u64> {
            let data = read(from)?;
            write(to, &data)?;
            Ok(data.len() as u64)
        }

        pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<()> {
            copy(&from, to)?;
            remove_file(from)
        }

        pub fn create_dir_all(_: impl AsRef<Path>) -> Result<()> {
            Ok(())
        }

        pub fn read_dir(_: impl AsRef<Path>) -> Result<std::fs::ReadDir> {
            Err(Error::from(ErrorKind::NotFound))
        }
    }
}
