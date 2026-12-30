//! RD-EverSearch.exe — 图形界面版（纯 GUI，双击即用，类 Everything 搜索窗）
//!
//! 不管带不带参数都只打开图形窗口；命令行版本请用 RD-EverSearch-CLI.exe。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // 可选：RD-EverSearch.exe --drives E,F 只索引指定盘；其余参数一律忽略，始终以窗口形式启动
    let mut drives: Option<Vec<String>> = None;
    let mut i = 0;
    while i < args.len() {
        if (args[i] == "--drives" || args[i] == "-d") && i + 1 < args.len() {
            drives = Some(rd_eversearch::build::parse_drives(&args[i + 1]));
            i += 2;
        } else if let Some(v) = args[i].strip_prefix("--drives=") {
            drives = Some(rd_eversearch::build::parse_drives(v));
            i += 1;
        } else {
            i += 1;
        }
    }
    rd_eversearch::gui::run(drives);
}