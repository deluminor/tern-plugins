use super::layout::Point3;
use super::projection::GraphProjection;
use serde_json::json;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const PAGE: &str = "index.html";
const DATA_PREFIX: &str = "data-";
const DATA_SUFFIX: &str = ".js";
const RUN_TAG_LEN: usize = 8;

macro_rules! assets {
    ($($name:literal),* $(,)?) => {
        [$(($name, include_str!(concat!("../../../../plugins/knowledge/web/", $name)))),*]
    };
}

const ASSETS: [(&str, &str); 14] = assets![
    "index.html",
    "camera.js",
    "octree.js",
    "simulation.js",
    "emphasis.js",
    "labels.js",
    "model.js",
    "frame.js",
    "shaders.js",
    "gl.js",
    "paint.js",
    "view.js",
    "input.js",
    "main.js",
];

/// The graph page and its data files share one folder: a `file://` page
/// loads its scripts from beside it, and the folder outlives no helper run.
/// Data names carry a per-run tag: a restarted helper starts its versions
/// over, and an unchanged name would leave the page on the old graph.
pub struct GraphPage {
    dir: PathBuf,
    run: String,
}

fn is_data(name: &str) -> bool {
    name.starts_with(DATA_PREFIX) && name.ends_with(DATA_SUFFIX)
}

/// Percent-encodes everything outside RFC 3986's unreserved set, plus `keep`.
fn encode(text: &str, keep: &[u8]) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) || keep.contains(&byte) {
            out.push(byte as char);
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

fn rounded(value: f32) -> f64 {
    (f64::from(value) * 10.).round() / 10.
}

pub fn data_script(projection: &GraphProjection, positions: &[Point3]) -> String {
    let nodes: Vec<_> = projection
        .nodes
        .iter()
        .map(|node| json!([node.path, node.title, node.degree]))
        .collect();
    let positions: Vec<f64> = positions
        .iter()
        .flatten()
        .map(|value| rounded(*value))
        .collect();
    let edges: Vec<usize> = projection
        .edges
        .iter()
        .flat_map(|edge| [edge.source, edge.target])
        .collect();
    let data = json!({ "nodes": nodes, "positions": positions, "edges": edges });
    format!("KG.load({data});\n")
}

impl GraphPage {
    pub fn install(dir: &Path) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        for (name, text) in ASSETS {
            let path = dir.join(name);
            if fs::read_to_string(&path).ok().as_deref() != Some(text) {
                fs::write(&path, text)?;
            }
        }
        let run = uuid::Uuid::new_v4().simple().to_string();
        let page = Self {
            dir: dir.to_path_buf(),
            run: run[..RUN_TAG_LEN].to_string(),
        };
        page.remove(|_| true)?;
        Ok(page)
    }

    fn remove(&self, doomed: impl Fn(&str) -> bool) -> io::Result<()> {
        for entry in fs::read_dir(&self.dir)? {
            let name = entry?.file_name();
            let name = name.to_string_lossy();
            if is_data(&name) && doomed(&name) {
                fs::remove_file(self.dir.join(name.as_ref()))?;
            }
        }
        Ok(())
    }

    fn pane_prefix(&self, pane: u64) -> String {
        format!("{DATA_PREFIX}{}-{pane}-", self.run)
    }

    /// Writes a pane's graph and returns the file name for the page. The
    /// previously published file stays one more round, as the page may still
    /// be loading it.
    pub fn publish(
        &self,
        pane: u64,
        version: u64,
        previous: Option<&str>,
        projection: &GraphProjection,
        positions: &[Point3],
    ) -> io::Result<String> {
        let prefix = self.pane_prefix(pane);
        let name = format!("{prefix}{version}{DATA_SUFFIX}");
        fs::write(self.dir.join(&name), data_script(projection, positions))?;
        self.remove(|other| {
            other.starts_with(&prefix) && other != name && Some(other) != previous
        })?;
        Ok(name)
    }

    pub fn forget(&self, pane: u64) -> io::Result<()> {
        let prefix = self.pane_prefix(pane);
        self.remove(|name| name.starts_with(&prefix))
    }

    pub fn url(&self, state: &PageState) -> String {
        let page = encode(&self.dir.join(PAGE).to_string_lossy(), b"/");
        let flag = |on: bool| if on { "1" } else { "0" };
        let mut url = format!("file://{page}#d={}", encode(state.data, &[]));
        if let Some(selected) = state.selected {
            let _ = write!(url, "&s={}", encode(selected, &[]));
        }
        let _ = write!(
            url,
            "&n={}&m={}",
            flag(state.neighborhood),
            flag(state.reduce_motion)
        );
        url
    }
}

pub struct PageState<'a> {
    pub data: &'a str,
    pub selected: Option<&'a str>,
    pub neighborhood: bool,
    pub reduce_motion: bool,
}
