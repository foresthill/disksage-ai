//! SVG rendering for the free-space trend chart. Split out of `trend.rs` to keep
//! the data model, storage and summary logic there and the (larger) chart drawing
//! here. Pure presentation: it takes already-loaded, already-downsampled points
//! (see `trend::Point` / `trend::downsample`) and returns a dependency-free inline
//! SVG plus its hover-tooltip script. No behaviour change from the original.

use crate::lang::is_ja;
use crate::trend::Point;
use crate::util::{esc, human};

/// A minimal, dependency-free SVG line chart of free space over the recorded
/// points. The Y axis is scaled to the free-space *range* (not 0..total) so the
/// rise and fall people care about is actually visible rather than a flat line
/// hugging the bottom of a 460 GB disk.
pub(crate) fn svg_chart(pts: &[Point]) -> String {
    let w = 820.0_f64;
    let h = 260.0_f64;
    let (ml, mr, mt, mb) = (64.0_f64, 16.0_f64, 16.0_f64, 34.0_f64);
    let pw = w - ml - mr;
    let ph = h - mt - mb;

    let min = pts.iter().map(|p| p.free).min().unwrap_or(0);
    let max = pts.iter().map(|p| p.free).max().unwrap_or(0);
    // Pad the range so a flat series still has headroom, and so the line never
    // sits exactly on the top/bottom edge.
    let span = (max - min).max(1) as f64;
    let lo = min as f64 - span * 0.15;
    let hi = max as f64 + span * 0.15;
    let range = (hi - lo).max(1.0);

    let n = pts.len();
    let x = |i: usize| ml + pw * (i as f64) / ((n - 1) as f64);
    let y = |free: u64| mt + ph * (1.0 - (free as f64 - lo) / range);

    // Polyline through every point + a filled area under it for readability.
    // Each point also gets an invisible hit-circle carrying the exact figures, so
    // hovering shows a tooltip with the precise free space and timestamp.
    let mut line = String::new();
    let mut area = format!("{:.1},{:.1} ", ml, mt + ph);
    let mut hits = String::new();
    for (i, p) in pts.iter().enumerate() {
        let (px, py) = (x(i), y(p.free));
        line.push_str(&format!("{px:.1},{py:.1} "));
        area.push_str(&format!("{px:.1},{py:.1} "));
        // Tooltip lines: timestamp (marked when it's a scan point) + exact free.
        let ts_lbl = if p.scan {
            format!(
                "{} {}",
                p.ts,
                if is_ja() {
                    "◆ スキャン時"
                } else {
                    "◆ scan"
                }
            )
        } else {
            p.ts.clone()
        };
        let free_lbl = if is_ja() {
            format!("空き {}", human(p.free))
        } else {
            format!("Free {}", human(p.free))
        };
        hits.push_str(&format!(
            "<circle cx='{px:.1}' cy='{py:.1}' r='7' fill='transparent' pointer-events='all' \
             class='ds-hit' data-ts='{ts}' data-free='{fl}'/>",
            ts = esc(&ts_lbl),
            fl = esc(&free_lbl),
        ));
    }
    area.push_str(&format!("{:.1},{:.1}", ml + pw, mt + ph));

    // Y gridlines + labels at hi / mid / lo (shown as free-space figures).
    let mut grid = String::new();
    for (frac, val) in [(0.0, hi), (0.5, (hi + lo) / 2.0), (1.0, lo)] {
        let gy = mt + ph * frac;
        grid.push_str(&format!(
            "<line x1='{ml:.1}' y1='{gy:.1}' x2='{:.1}' y2='{gy:.1}' stroke='#eaeef2' stroke-width='1'/>\
             <text x='{:.1}' y='{:.1}' font-size='11' fill='#57606a' text-anchor='end'>{}</text>",
            ml + pw,
            ml - 8.0,
            gy + 4.0,
            esc(&human(val.max(0.0) as u64)),
        ));
    }

    // Scan points get an emphasised orange diamond so "the moment you scanned"
    // stands out from the routine periodic samples.
    let mut scans = String::new();
    for (i, p) in pts.iter().enumerate() {
        if p.scan {
            let (sx, sy) = (x(i), y(p.free));
            scans.push_str(&format!(
                "<path d='M {sx:.1} {:.1} L {:.1} {sy:.1} L {sx:.1} {:.1} L {:.1} {sy:.1} Z' \
                 fill='#fb8500' stroke='#fff' stroke-width='1'/>",
                sy - 4.5,
                sx + 4.5,
                sy + 4.5,
                sx - 4.5,
            ));
        }
    }

    // Latest point marker.
    let (lx, ly) = (x(n - 1), y(pts[n - 1].free));

    // X labels: first and last timestamps (date + time is long, show as-is).
    let x_first = &first_ts(pts);
    let x_last = &pts[n - 1].ts;

    let svg = format!(
        "<svg id='ds-trend-svg' viewBox='0 0 {w:.0} {h:.0}' width='100%' style='max-width:{w:.0}px;height:auto;\
         border:1px solid #d0d7de;border-radius:10px;background:#fff'>\
         {grid}\
         <polyline points='{area}' fill='#0969da' fill-opacity='0.08' stroke='none'/>\
         <polyline points='{line}' fill='none' stroke='#0969da' stroke-width='2' \
         stroke-linejoin='round' stroke-linecap='round'/>\
         {scans}\
         <circle cx='{lx:.1}' cy='{ly:.1}' r='3.5' fill='#0969da'/>\
         <text x='{ml:.1}' y='{tb:.1}' font-size='11' fill='#57606a' text-anchor='start'>{xf}</text>\
         <text x='{xr:.1}' y='{tb:.1}' font-size='11' fill='#57606a' text-anchor='end'>{xl}</text>\
         {hits}\
         <g id='ds-tt' style='display:none' pointer-events='none'>\
         <rect id='ds-tt-bg' rx='6' fill='#1f2328' opacity='0.92'/>\
         <text id='ds-tt-tx' font-size='11' fill='#fff' text-anchor='middle'>\
         <tspan id='ds-tt-l1' x='0' y='0'></tspan><tspan id='ds-tt-l2' x='0' y='0'></tspan></text>\
         </g>\
         </svg>\
         <div style='color:#57606a;font-size:12px;margin-top:8px'>\
         <span style='color:#0969da'>—</span> {note} &nbsp; \
         <span style='color:#fb8500'>◆</span> {scan_legend}</div>",
        tb = h - 12.0,
        xr = ml + pw,
        xf = esc(x_first),
        xl = esc(x_last),
        note = if is_ja() {
            "空き容量（縦軸は増減が見えるよう自動ズーム・横軸は時間）"
        } else {
            "free space (Y auto-zoomed so changes show; X = time)"
        },
        scan_legend = if is_ja() {
            "スキャンした時点"
        } else {
            "a point recorded at scan time"
        },
    );
    format!("{svg}{TOOLTIP_JS}")
}

/// Hover behaviour for the trend chart. Each `.ds-hit` circle carries the exact
/// figures in `data-ts` / `data-free`; on hover we fill the in-SVG tooltip (so it
/// scales with the chart), size the background to the text via getBBox, and clamp
/// it inside the chart. Text is set with `textContent` only (never HTML), so the
/// server-escaped labels can't inject markup. No external script.
const TOOLTIP_JS: &str = r#"<script>(function(){
var svg=document.getElementById('ds-trend-svg');if(!svg)return;
var tt=document.getElementById('ds-tt'),bg=document.getElementById('ds-tt-bg'),
tx=document.getElementById('ds-tt-tx'),l1=document.getElementById('ds-tt-l1'),
l2=document.getElementById('ds-tt-l2');
var W=820,PAD=6,LH=14;
function show(c){
var x=parseFloat(c.getAttribute('cx')),y=parseFloat(c.getAttribute('cy'));
l1.textContent=c.getAttribute('data-ts')||'';
l2.textContent=c.getAttribute('data-free')||'';
var below=y<58;var top=below?y+12:y-34;
l1.setAttribute('x',x);l1.setAttribute('y',top);
l2.setAttribute('x',x);l2.setAttribute('y',top+LH);
tt.style.display='';
var b=tx.getBBox();var bw=b.width+PAD*2,bh=b.height+PAD*2;
var dx=0,left=x-bw/2,right=x+bw/2;
if(left<2)dx=2-left;else if(right>W-2)dx=(W-2)-right;
if(dx){l1.setAttribute('x',x+dx);l2.setAttribute('x',x+dx);b=tx.getBBox();}
bg.setAttribute('x',b.x-PAD);bg.setAttribute('y',b.y-PAD);
bg.setAttribute('width',bw);bg.setAttribute('height',bh);
}
function hide(){tt.style.display='none';}
svg.querySelectorAll('.ds-hit').forEach(function(c){
c.addEventListener('mouseenter',function(){show(c);});
c.addEventListener('mouseleave',hide);});
})();</script>"#;

fn first_ts(pts: &[Point]) -> String {
    pts.first().map(|p| p.ts.clone()).unwrap_or_default()
}
