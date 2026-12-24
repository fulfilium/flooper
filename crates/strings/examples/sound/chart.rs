//! A chart as an SVG file: dots and lines on two axes.

use std::fmt::Write;

pub enum Scale {
    Even,
    /// Each step is the same part.
    Parts,
}

pub struct Axis {
    pub name: &'static str,
    pub scale: Scale,
    /// Where the lines and the numbers are. The first and the last are the ends.
    pub ticks: &'static [f64],
}

pub enum Mark {
    /// What was measured here.
    Dots,
    Line,
    /// What others published.
    Dashes,
}

pub struct Series {
    pub name: String,
    pub colour: &'static str,
    pub mark: Mark,
    pub points: Vec<[f64; 2]>,
}

pub const COLOURS: [&str; 4] = ["#257de0", "#f47230", "#00b894", "#6a4ce2"];
const INK: &str = "#191919";
const FAINT: &str = "#666666";
/// The left, right, top and bottom of the plot.
const PLOT: [f64; 4] = [70.0, 760.0, 80.0, 380.0];

impl Axis {
    fn at(&self, value: f64, from: f64, to: f64) -> f64 {
        let place = |x: f64| match self.scale {
            Scale::Even => x,
            Scale::Parts => x.ln(),
        };
        let [first, last] = [self.ticks[0], self.ticks[self.ticks.len() - 1]].map(place);
        from + (place(value) - first) / (last - first) * (to - from)
    }

    /// The value, or the end that is nearest to it.
    fn within(&self, value: f64) -> f64 {
        value.clamp(self.ticks[0], self.ticks[self.ticks.len() - 1])
    }
}

pub fn chart(title: &str, x: &Axis, y: &Axis, series: &[Series]) -> String {
    let [left, right, top, bottom] = PLOT;
    let mut svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 800 430' font-family='system-ui, sans-serif' font-size='13'>\n\
         <rect width='800' height='430' fill='#ffffff'/>\n<text x='20' y='26' font-size='16' font-weight='600' fill='{INK}'>{title}</text>\n"
    );
    let mut line = |text: std::fmt::Arguments| writeln!(svg, "{text}").expect("a string takes it");
    for &tick in y.ticks {
        let at = y.at(tick, bottom, top);
        line(format_args!(
            "<path d='M{left} {at:.1}H{right}' stroke='#e7e7e7'/>"
        ));
        line(format_args!(
            "<text x='{}' y='{:.1}' text-anchor='end' fill='{FAINT}'>{tick}</text>",
            left - 8.0,
            at + 4.0
        ));
    }
    for &tick in x.ticks {
        let at = x.at(tick, left, right);
        line(format_args!(
            "<path d='M{at:.1} {bottom}v5' stroke='#c2c2c2'/>"
        ));
        line(format_args!(
            "<text x='{at:.1}' y='{}' text-anchor='middle' fill='{FAINT}'>{tick}</text>",
            bottom + 20.0
        ));
    }
    line(format_args!(
        "<text x='{right}' y='{}' text-anchor='end' fill='{FAINT}'>{}</text>",
        bottom + 40.0,
        x.name
    ));
    line(format_args!(
        "<text x='20' y='{}' fill='{FAINT}'>{}</text>",
        top - 14.0,
        y.name
    ));
    let mut legend = 20.0;
    for Series {
        name,
        colour,
        mark,
        points,
    } in series
    {
        let places: Vec<_> = points
            .iter()
            .map(|&[a, b]| [x.at(a, left, right), y.at(y.within(b), bottom, top)])
            .collect();
        let path: Vec<_> = places
            .iter()
            .map(|[a, b]| format!("{a:.1} {b:.1}"))
            .collect();
        let key = legend + 8.0;
        match mark {
            Mark::Dots => {
                for [a, b] in places.iter().chain([&[key, 45.0]]) {
                    line(format_args!(
                        "<circle cx='{a:.1}' cy='{b:.1}' r='4' fill='{colour}' stroke='#ffffff'/>"
                    ));
                }
            }
            Mark::Line | Mark::Dashes => {
                let dashes = if matches!(mark, Mark::Dashes) {
                    " stroke-dasharray='6 4'"
                } else {
                    ""
                };
                let paint = format!(
                    "fill='none' stroke='{colour}' stroke-width='2' stroke-linejoin='round'{dashes}"
                );
                line(format_args!("<path d='M{}' {paint}/>", path.join("L")));
                line(format_args!("<path d='M{legend} 45h16' {paint}/>"));
            }
        }
        line(format_args!(
            "<text x='{}' y='49' fill='{INK}'>{name}</text>",
            legend + 22.0
        ));
        legend += 40.0 + 7.0 * f64::from(u32::try_from(name.len()).expect("a short name"));
    }
    svg.push_str("</svg>\n");
    svg
}
