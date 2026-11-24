fn main() {
    // This should be good for any compile - Linux etc 
    // Forces Tauri to generate and link the Windows app manifest,
    // which explicitly maps Comctl32.dll v6 and enables TaskDialogIndirect.
    tauri_build::build();
}
