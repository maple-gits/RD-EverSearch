//! RD-EverSearch-CLI.exe — 控制台版（交互搜索 / 一次性搜索 / 索引命令）

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    rd_eversearch::cli::run(args);
}