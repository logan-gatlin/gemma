use std::{
    fs, io,
    path::{Path, PathBuf, absolute},
    sync::{Arc, Mutex},
    thread,
};
use windows::Win32::{
    Foundation::E_ABORT,
    System::Com::{
        CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
        CoUninitialize,
    },
    UI::Shell::{
        FOF_ALLOWUNDO, FOF_NO_UI, FOFX_EARLYFAILURE, FOFX_RECYCLEONDELETE, FileOperation,
        IFileOperation, IFileOperationProgressSink, IFileOperationProgressSink_Impl, IShellItem,
        SHCreateItemFromParsingName, SIGDN_FILESYSPATH, TSF_DELETE_RECYCLE_IF_POSSIBLE,
    },
};
use windows_core::{HRESULT, HSTRING, PCWSTR, Ref, Result, implement};

#[implement(IFileOperationProgressSink)]
struct Witness(Arc<Mutex<Option<PathBuf>>>);

impl IFileOperationProgressSink_Impl for Witness_Impl {
    fn PreDeleteItem(&self, flags: u32, _: Ref<IShellItem>) -> Result<()> {
        let keeps = flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 != 0;
        if keeps { Ok(()) } else { Err(E_ABORT.into()) }
    }

    fn PostDeleteItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: HRESULT,
        now: Ref<IShellItem>,
    ) -> Result<()> {
        if let Some(now) = now.as_ref()
            && let Ok(name) = unsafe { now.GetDisplayName(SIGDN_FILESYSPATH) }
        {
            unsafe {
                *self.0.lock().unwrap() = name.to_string().ok().map(PathBuf::from);
                CoTaskMemFree(Some(name.0.cast()));
            }
        }
        Ok(())
    }

    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }

    fn FinishOperations(&self, _: HRESULT) -> Result<()> {
        Ok(())
    }

    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }

    fn PostRenameItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }

    fn PreMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
    ) -> Result<()> {
        Ok(())
    }

    fn PostMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }

    fn PreCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
    ) -> Result<()> {
        Ok(())
    }

    fn PostCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }

    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }

    fn PostNewItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }

    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> {
        Ok(())
    }

    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }

    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }

    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}

unsafe fn recycle(path: &Path) -> Result<Option<PathBuf>> {
    unsafe {
        let place = Arc::default();
        let witness: IFileOperationProgressSink = Witness(Arc::clone(&place)).into();
        let work: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
        work.SetOperationFlags(
            FOF_ALLOWUNDO | FOF_NO_UI | FOFX_RECYCLEONDELETE | FOFX_EARLYFAILURE,
        )?;
        work.DeleteItem(&item, &witness)?;
        work.PerformOperations()?;
        Ok(place.lock().unwrap().take())
    }
}

pub fn trash(path: &Path) -> io::Result<Option<PathBuf>> {
    let path = absolute(path)?;
    let work = || unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let place = recycle(&path);
        CoUninitialize();
        place
    };
    let place = thread::scope(|scope| scope.spawn(work).join().unwrap())?;
    if fs::symlink_metadata(&path).is_ok() {
        let name = path.file_name().unwrap_or_default().display();
        let words = format!("{name} could not be moved to the trash.");
        return Err(io::Error::other(words));
    }
    Ok(place)
}

#[test]
fn what_goes_to_the_trash_of_windows_can_come_back() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("glow");
    fs::create_dir(&path).unwrap();
    fs::write(path.join("a"), "one").unwrap();
    let place = trash(&path).unwrap().unwrap();
    assert!(!path.exists());
    assert_eq!(fs::read_to_string(place.join("a")).unwrap(), "one");
    fs::rename(&place, &path).unwrap();
    super::forget(&place);
}
