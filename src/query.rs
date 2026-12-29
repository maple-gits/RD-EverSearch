//! 查询解析与匹配：空格分隔 = AND；支持 `*.rs` 通配符、`ext:rs,exe`、`is:dir`、`is:file`、
//! `path:xxx`、`-xxx` / `-ext:tmp` 排除，以及含 `\` 或 `/` 的词自动按完整路径匹配。

use crate::index::Index;

#[derive(Clone, Debug)]
pub enum Term {
    /// 不区分大小写的子串
    Sub(String),
    /// 通配符（* 与 ?），模式已转小写
    Glob(String),
}

impl Term {
    fn from(raw: &str) -> Term {
        if raw.contains('*') || raw.contains('?') {
            Term::Glob(raw.to_lowercase())
        } else {
            Term::Sub(raw.to_string())
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Query {
    pub name_terms: Vec<Term>,
    pub path_terms: Vec<Term>,
    pub not_name_terms: Vec<Term>,
    pub exts: Vec<String>,
    pub not_exts: Vec<String>,
    pub dir_only: bool,
    pub file_only: bool,
    /// 有效正条件数（用于判断是否是空查询）
    pub positive_count: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub d: u16,
    pub i: u32,
}

impl Query {
    pub fn parse(raw: &str) -> Query {
        let mut q = Query::default();
        for tok in raw.split_whitespace() {
            let (neg, body) = if let Some(rest) = tok.strip_prefix('-') {
                if rest.is_empty() {
                    continue;
                }
                (true, rest)
            } else {
                (false, tok)
            };
            let lower = body.to_lowercase();

            if let Some(rest) = lower.strip_prefix("ext:") {
                let list: Vec<String> = rest
                    .split(',')
                    .map(normalize_ext)
                    .filter(|s| !s.is_empty())
                    .collect();
                if list.is_empty() {
                    continue;
                }
                if neg {
                    q.not_exts.extend(list);
                } else {
                    q.positive_count += list.len();
                    q.exts.extend(list);
                }
                continue;
            }

            if !neg {
                match lower.as_str() {
                    "is:dir" | "type:dir" => {
                        q.dir_only = true;
                        q.positive_count += 1;
                        continue;
                    }
                    "is:file" | "type:file" => {
                        q.file_only = true;
                        q.positive_count += 1;
                        continue;
                    }
                    _ => {}
                }
            }

            if let Some(rest) = strip_prefix_ci(body, "path:") {
                let t = Term::from(rest);
                if neg {
                    q.not_name_terms.push(t);
                } else {
                    q.positive_count += 1;
                    q.path_terms.push(t);
                }
                continue;
            }

            let t = Term::from(body);
            if neg {
                q.not_name_terms.push(t);
            } else if body.contains('\\') || body.contains('/') {
                q.positive_count += 1;
                q.path_terms.push(t);
            } else {
                q.positive_count += 1;
                q.name_terms.push(t);
            }
        }
        q
    }

    pub fn is_empty(&self) -> bool {
        self.positive_count == 0
    }

    pub fn needs_path(&self) -> bool {
        !self.path_terms.is_empty()
    }

    #[inline]
    pub fn matches_name(&self, name: &str) -> bool {
        for t in &self.name_terms {
            if !term_matches(t, name) {
                return false;
            }
        }
        for t in &self.not_name_terms {
            if term_matches(t, name) {
                return false;
            }
        }
        // ext:rs,exe 是「或」关系，同时给出多个 ext: 也是「或」
        if !self.exts.is_empty() && !self.exts.iter().any(|e| ext_matches(name, e)) {
            return false;
        }
        for e in &self.not_exts {
            if ext_matches(name, e) {
                return false;
            }
        }
        true
    }
}

/// ASCII 前缀匹配（忽略大小写），返回原串去掉前缀后的部分
fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let pb = prefix.as_bytes();
    if s.len() >= pb.len() && s.as_bytes()[..pb.len()].eq_ignore_ascii_case(pb) {
        Some(&s[pb.len()..])
    } else {
        None
    }
}

/// `ext:*.rs` / `ext:.rs` / `ext:rs` 统一成 `rs`（小写、无点、无星号）
fn normalize_ext(s: &str) -> String {
    let s = s.trim().trim_start_matches('*').trim_start_matches('.').trim_end_matches('*');
    s.trim_start_matches('.').trim_end_matches('.').to_lowercase()
}

#[inline]
fn term_matches(t: &Term, s: &str) -> bool {
    match t {
        Term::Sub(sub) => contains_ci(s, sub),
        Term::Glob(pat) => glob_ci(s, pat),
    }
}

/// 取文件名最后一段的扩展名（小写）
#[inline]
fn ext_of(name: &str) -> Option<&str> {
    let dot = name.rfind('.')?;
    if dot + 1 >= name.len() {
        return None;
    }
    Some(&name[dot + 1..])
}

#[inline]
fn ext_matches(name: &str, ext_lower: &str) -> bool {
    match ext_of(name) {
        Some(e) => e.eq_ignore_ascii_case(ext_lower) || e.to_lowercase() == ext_lower,
        None => false,
    }
}

/// 不区分大小写的子串匹配。ASCII 场景走字节快路径，无分配；
/// 非 ASCII（如中文）退回小写化后的 contains。
pub fn contains_ci(hay: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let n = needle.as_bytes();
    let h = hay.as_bytes();
    if n.len() > h.len() {
        return false;
    }
    if needle.is_ascii() {
        h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n))
    } else {
        hay.to_lowercase().contains(&needle.to_lowercase())
    }
}

/// 通配符匹配（* 任意串，? 单个字符），不区分大小写。
/// `pat_lower` 已经小写化。纯 ASCII（或模式不含 `?`）时走字节快路径，零分配。
pub fn glob_ci(text: &str, pat_lower: &str) -> bool {
    if pat_lower.is_ascii() && (text.is_ascii() || !pat_lower.as_bytes().contains(&b'?')) {
        wild_match_bytes(text.as_bytes(), pat_lower.as_bytes())
    } else {
        let tl = text.to_lowercase();
        let t: Vec<char> = tl.chars().collect();
        let p: Vec<char> = pat_lower.chars().collect();
        wild_match_chars(&t, &p)
    }
}

fn wild_match_bytes(t: &[u8], p: &[u8]) -> bool {
    let (mut ti, mut pi) = (0usize, 0usize);
    let mut star: usize = usize::MAX;
    let mut mark: usize = 0;
    while ti < t.len() {
        if pi < p.len() && (p[pi] == b'?' || p[pi].eq_ignore_ascii_case(&t[ti])) {
            ti += 1;
            pi += 1;
        } else if pi < p.len() && p[pi] == b'*' {
            star = pi;
            mark = ti;
            pi += 1;
        } else if star != usize::MAX {
            pi = star + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == b'*' {
        pi += 1;
    }
    pi == p.len()
}

fn wild_match_chars(t: &[char], p: &[char]) -> bool {
    let (mut ti, mut pi) = (0usize, 0usize);
    let mut star: usize = usize::MAX;
    let mut mark: usize = 0;
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            ti += 1;
            pi += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = pi;
            mark = ti;
            pi += 1;
        } else if star != usize::MAX {
            pi = star + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn cmp_name_ci(a: &str, b: &str) -> std::cmp::Ordering {
    if a.is_ascii() && b.is_ascii() {
        for (x, y) in a.bytes().zip(b.bytes()) {
            let lx = x.to_ascii_lowercase();
            let ly = y.to_ascii_lowercase();
            if lx != ly {
                return lx.cmp(&ly);
            }
        }
        a.len().cmp(&b.len())
    } else {
        a.to_lowercase().cmp(&b.to_lowercase())
    }
}

/// 在单个盘的索引中搜索：返回（最多 collect_cap 个条目下标，已按名称排序, 总命中数）
pub fn search_one(idx: &Index, q: &Query, collect_cap: usize) -> (Vec<u32>, usize) {
    let mut hits: Vec<u32> = Vec::new();
    let mut total = 0usize;
    let need_path = q.needs_path();
    let names = &idx.names;

    for i in 0..names.len() {
        let name = &names[i];
        if name.is_empty() {
            continue; // 卷根目录本身不算搜索结果
        }
        let is_dir = idx.is_dir(i);
        if q.dir_only && !is_dir {
            continue;
        }
        if q.file_only && is_dir {
            continue;
        }
        if !q.matches_name(name) {
            continue;
        }
        if need_path {
            let p = idx.path_of(i);
            if !q.path_terms.iter().all(|t| term_matches(t, &p)) {
                continue;
            }
        }
        total += 1;
        if hits.len() < collect_cap {
            hits.push(i as u32);
        }
    }

    if hits.len() <= 100_000 {
        hits.sort_by(|&a, &b| {
            cmp_name_ci(&names[a as usize], &names[b as usize]).then_with(|| a.cmp(&b))
        });
    }
    (hits, total)
}

/// 在所有索引中搜索，返回（最多 collect_cap 条已排序结果, 总命中数）
pub fn run_search(indexes: &[Index], q: &Query, collect_cap: usize) -> (Vec<Hit>, usize) {
    let mut hits: Vec<Hit> = Vec::new();
    let mut total = 0usize;
    for (d, idx) in indexes.iter().enumerate() {
        let remaining = collect_cap.saturating_sub(hits.len());
        let (local, t) = search_one(idx, q, remaining);
        total += t;
        for i in local {
            hits.push(Hit {
                d: d as u16,
                i,
            });
        }
    }
    if hits.len() <= 200_000 {
        hits.sort_by(|a, b| {
            let na = &indexes[a.d as usize].names[a.i as usize];
            let nb = &indexes[b.d as usize].names[b.i as usize];
            cmp_name_ci(na, nb)
                .then_with(|| a.d.cmp(&b.d))
                .then_with(|| a.i.cmp(&b.i))
        });
    }
    (hits, total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_parsing_and_matching() {
        let q = Query::parse("*.rs");
        assert!(q.matches_name("main.rs"));
        assert!(q.matches_name("MAIN.RS"));
        assert!(!q.matches_name("main.rs.bak"));

        let q = Query::parse("ext:rs,exe is:file -test");
        assert!(q.file_only);
        assert!(q.matches_name("app.exe"));
        assert!(q.matches_name("utils.RS"));
        assert!(!q.matches_name("app.exe.tmp"));
        assert!(!q.matches_name("test.rs"));

        let q = Query::parse("报告 path:\\Users -ext:tmp");
        assert_eq!(q.name_terms.len(), 1);
        assert_eq!(q.path_terms.len(), 1);
        assert_eq!(q.not_exts, vec!["tmp".to_string()]);
        assert!(q.needs_path());

        // 含反斜杠的词自动归入路径匹配
        let q = Query::parse(r"src\main");
        assert!(q.name_terms.is_empty());
        assert_eq!(q.path_terms.len(), 1);

        // 纯排除词不算有效查询
        assert!(Query::parse("-tmp").is_empty());
        assert!(Query::parse("").is_empty());
        assert!(!Query::parse("is:dir").is_empty());
    }

    #[test]
    fn case_insensitive_query_syntax() {
        // 前缀写法（PATH: / EXT: / IS:）也必须忽略大小写
        let q = Query::parse(r"PATH:C:\USERS\G3810 -EXT:TMP");
        assert_eq!(q.name_terms.len(), 0);
        assert_eq!(q.path_terms.len(), 1);
        assert_eq!(q.not_exts, vec!["tmp".to_string()]);
        assert!(term_matches(&q.path_terms[0], r"C:\Users\g3810\notes.txt"));
        assert!(!term_matches(&q.path_terms[0], r"D:\Users\g3810\notes.txt"));

        let q = Query::parse("EXT:RS,EXE IS:FILE");
        assert!(q.file_only);
        assert!(q.matches_name("APP.EXE"));
        assert!(q.matches_name("main.rs"));
        assert!(!q.matches_name("main.rs.bak"));

        let q = Query::parse("Path:C:\\USERS\\G3810");
        assert_eq!(q.path_terms.len(), 1);
        assert!(q.path_terms.iter().all(|t| term_matches(t, r"c:\users\g3810\file.txt")));
    }

    #[test]
    fn ci_and_glob() {
        assert!(contains_ci("报告2026.DOCX", "2026"));
        assert!(contains_ci("Report_Final.PDF", "final"));
        assert!(contains_ci("年度总结（终稿）.docx", "终稿"));
        assert!(!contains_ci("abc", "abcd"));

        assert!(glob_ci("Cargo.toml", "cargo.*"));
        assert!(glob_ci("setup1.exe", "setup?.exe"));
        assert!(!glob_ci("setup12.exe", "setup?.exe"));
        assert!(glob_ci("a.b.c.rs", "*.rs"));
        assert!(glob_ci("REPORT.DOCX", "report.*"));
        assert!(glob_ci("文档终稿.docx", "*终稿*"));
        assert!(!glob_ci("文档初稿.docx", "*终稿*"));
    }
}