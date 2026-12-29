pub mod color;
pub mod convertPath;
pub mod dividePath;
pub mod morphPath;
#[path = "parseSVG.rs"]
pub mod parse_svg;
#[path = "parseXML.rs"]
mod parse_xml;
pub mod path;
mod transformPath;

pub use parse_svg::parseSVG;
pub use transformPath::transformPath;
