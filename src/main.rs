use orgize::{ast::Headline, Org, export::HtmlExport};
use walkdir::{DirEntry, WalkDir};
use std::path::{Path, PathBuf};
use itertools::Itertools;
use rowan::ast::AstNode;
use std::error::Error;
use slugify::slugify;
use anyhow::Result;
use clap::Parser;
use std::fs;

#[derive(Parser, Debug)]
struct Args {
    org: PathBuf,
    out: PathBuf,
}

fn get_org_files(path: impl AsRef<Path>) -> impl Iterator<Item = Result<DirEntry>> {
    WalkDir::new(path)
        .into_iter()
        .filter_ok(is_org)
        .map(to_any)
}

fn to_any<T, E>(res: std::result::Result<T, E>) -> Result<T>
where
    E: Error + Send + Sync + 'static
{
    res.map_err(anyhow::Error::from)
}

fn get_blogs(path: impl AsRef<Path>) -> Result<impl Iterator<Item = Headline>> {
    let str = std::fs::read_to_string(path)?;
    let doc = Org::parse(&str).document();

    let iter = doc
        .headlines()
        .filter(|x| {
            x.tags()
             .any(|x| x == "blog")
        });

    Ok(iter)
}

fn is_org(str: &DirEntry) -> bool {
    str
        .file_name()
        .to_str()
        .map(|x| x.ends_with(".org"))
        .unwrap_or(false)
}

fn blogs(path: impl AsRef<Path>) -> impl Iterator<Item = Result<Blog>> {
    get_org_files(path)
        .map_ok(|x| x.into_path())
        .map(|x| x.and_then(get_blogs))
        .flatten_ok()
        .map_ok(Blog::new)
}

pub struct Blog {
    pub html: String,
    pub name: String,
}

pub trait BlogRenderer {
    fn render(&mut self, blog: &Blog) -> String;
}

#[derive(Default)]
pub struct DefaultRenderer;

impl BlogRenderer for DefaultRenderer {
    fn render(&mut self, blog: &Blog) -> String {
        format!(
            "<!DOCTYPE html><html><head><title>{}</title></head><body>{}</body></html>",
            blog.name,
            blog.html,
        )
    }
}

impl Blog {
    pub fn write<R>(self, path: impl AsRef<Path>) -> Result<()>
    where
        R: BlogRenderer + Default
    {
        let contents = R::default().render(&self);
        let slug     = slugify!(&self.name);

        let dir_path = path
            .as_ref()
            .join(&slug);

        let idx_path = dir_path
            .join("index.html");

        fs::create_dir_all(dir_path)?;
        fs::write(idx_path, contents)?;

        Ok(())
    }

    pub fn new(line: Headline) -> Self {
        let mut html = HtmlExport::default();
        let     name = line.title_raw();

        html.render(line.syntax());

        let     html = html.finish();

        Self {
            html,
            name,
        }
    }
}

fn main() -> Result<()> {
    let args = Args::parse();

    for blog in blogs(&args.org) {
        blog.and_then(|x| {
            x.write::<DefaultRenderer>(&args.out)
        })?;
    }

    Ok(())
}
