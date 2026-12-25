use autoclicker_core::ProcessMemory;
use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSizeEx};

pub struct Win32ProcessMemory;

impl ProcessMemory for Win32ProcessMemory {
    fn trim_working_set(&self) -> bool {
        unsafe {
            let handle = GetCurrentProcess();
            SetProcessWorkingSetSizeEx(handle, usize::MAX, usize::MAX, Default::default()).is_ok()
        }
    }
}
