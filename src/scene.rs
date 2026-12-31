use crate::Reading;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlBuffer, WebGlProgram, WebGlShader,
    WebGlVertexArrayObject,
};

const VS: &str = "#version 300 es
layout(location=0) in vec3 point; layout(location=1) in vec2 uv;
out vec2 tex; void main(){gl_Position=vec4(point.xy*point.z,0.,point.z);tex=uv;}";
const FS: &str = "#version 300 es
precision highp float; in vec2 tex; uniform vec4 tint; uniform int effect;
out vec4 color;
float hash(vec2 v){return fract(sin(dot(v,vec2(123.54,47.31)))*43758.5453);}
void main(){vec2 grid=tex*(effect==2?vec2(7.,30.):vec2(23.,15.));
vec2 id=floor(grid);vec2 p=fract(grid)-vec2(.3+.4*hash(id),.3+.4*hash(id+2.));
float r=hash(id+4.);vec3 c=tint.rgb*(.94+.11*tex.y);
if(effect==1){float d=length(p*vec2(1.,.73)); c=mix(c,vec3(.77,.92,1.),.24+.20*(1.-smoothstep(.02,.46,d))); if(r>.40){c=mix(c,c*.48,1.-smoothstep(.07,.13,d)); c=mix(c,vec3(.88,.98,1.),1.-smoothstep(.024,.065,length((p+vec2(.035,.05))*vec2(1.,.73))));}}
if(effect==2 && r>.40){c=mix(c,vec3(.08,.12,.09),.88*(1.-smoothstep(.04,.33*r,length(p))));}
if(effect==3){c=mix(vec3(.065,.115,.24),vec3(.19,.39,.53),tex.y); c+=vec3(.72)*(1.-smoothstep(.023,.075,length(p)))*step(.72,r);}
if(effect==4){c*=.95+.07*step(.018,fract(tex.x*12.))*step(.025,fract(tex.y*7.));}
color=vec4(c,tint.a);}";

pub struct Renderer {
    gl: Gl,
    program: WebGlProgram,
    _vao: WebGlVertexArrayObject,
    buffer: WebGlBuffer,
}
fn shader(gl: &Gl, kind: u32, text: &str) -> Option<WebGlShader> {
    let s = gl.create_shader(kind)?;
    gl.shader_source(&s, text);
    gl.compile_shader(&s);
    gl.get_shader_parameter(&s, Gl::COMPILE_STATUS)
        .as_bool()?
        .then_some(s)
}
impl Renderer {
    pub fn new(canvas: &HtmlCanvasElement) -> Option<Self> {
        let gl = canvas.get_context("webgl2").ok()??.dyn_into::<Gl>().ok()?;
        let program = gl.create_program()?;
        gl.attach_shader(&program, &shader(&gl, Gl::VERTEX_SHADER, VS)?);
        gl.attach_shader(&program, &shader(&gl, Gl::FRAGMENT_SHADER, FS)?);
        gl.link_program(&program);
        if !gl
            .get_program_parameter(&program, Gl::LINK_STATUS)
            .as_bool()?
        {
            return None;
        }
        let vao = gl.create_vertex_array()?;
        gl.bind_vertex_array(Some(&vao));
        let buffer = gl.create_buffer()?;
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&buffer));
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_with_i32(0, 3, Gl::FLOAT, false, 20, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_with_i32(1, 2, Gl::FLOAT, false, 20, 12);
        Some(Self {
            gl,
            program,
            _vao: vao,
            buffer,
        })
    }
    pub fn lost(&self) -> bool {
        self.gl.is_context_lost()
    }
    pub fn draw(
        &self,
        w: i32,
        h: i32,
        faces: &[Face],
        now: [Reading; 5],
        a: Option<[Reading; 5]>,
        outside: f64,
    ) {
        let g = &self.gl;
        g.viewport(0, 0, w, h);
        g.clear_color(0.035, 0.065, 0.12, 1.);
        g.clear(Gl::COLOR_BUFFER_BIT);
        g.enable(Gl::BLEND);
        g.blend_func(Gl::SRC_ALPHA, Gl::ONE_MINUS_SRC_ALPHA);
        g.use_program(Some(&self.program));
        g.bind_buffer(Gl::ARRAY_BUFFER, Some(&self.buffer));
        let tint = g.get_uniform_location(&self.program, "tint");
        let effect = g.get_uniform_location(&self.program, "effect");
        let paint = |p: &[[f32; 3]; 4], c: [f32; 3], alpha: f32, fx: i32, line: bool| {
            let mut data = Vec::with_capacity(20);
            for (v, uv) in p.iter().zip([[0., 0.], [0., 1.], [1., 1.], [1., 0.]]) {
                data.extend(v);
                data.extend(uv);
            }
            let arr = js_sys::Float32Array::from(data.as_slice());
            g.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &arr, Gl::STREAM_DRAW);
            g.uniform4f(tint.as_ref(), c[0], c[1], c[2], alpha);
            g.uniform1i(effect.as_ref(), fx);
            g.draw_arrays(
                if line {
                    Gl::LINE_LOOP
                } else {
                    Gl::TRIANGLE_FAN
                },
                0,
                4,
            );
        };
        paint(
            &[[-1., -1., 1.], [-1., 1., 1.], [1., 1., 1.], [1., -1., 1.]],
            [0.; 3],
            1.,
            3,
            false,
        );
        for f in faces {
            let mut c = if f.id < 5 {
                heat(now[f.id].temp)
            } else {
                [0.19, 0.25, 0.32]
            };
            let fx = if f.id == 5 {
                4
            } else if now[f.id].wet {
                1
            } else if now[f.id].mold {
                2
            } else {
                0
            };
            if f.id == 0 {
                c = [c[0] * 0.9, c[1] * 0.93, c[2]];
            }
            paint(
                &f.p,
                c,
                if f.id == 0 && !now[0].wet { 0.79 } else { 1. },
                fx,
                false,
            );
            paint(&f.p, [0.055, 0.10, 0.17], 0.50, 0, true);
            if let Some(prev) = a.filter(|_| f.id < 5) {
                let mut ghost = f.p;
                for p in &mut ghost {
                    p[0] += 0.014;
                    p[1] += 0.023;
                }
                paint(&ghost, heat(prev[f.id].temp), 0.23, 0, false);
                paint(&ghost, [0.82, 0.96, 1.], 0.76, 0, true);
            }
        }
        // An outdoor horizon cue: colder conditions give the docked marker a bluer tint.
        let edge = [
            [0.91, -0.82, 1.],
            [0.91, 0.77, 1.],
            [0.918, 0.77, 1.],
            [0.918, -0.82, 1.],
        ];
        paint(&edge, heat(outside), 0.55, 0, false);
    }
}

pub fn heat(t: f64) -> [f32; 3] {
    let f = ((t + 8.) / 34.).clamp(0., 1.) as f32;
    let (a, b, p) = if f < 0.55 {
        ([0.21, 0.35, 0.93], [0.25, 0.79, 0.77], f / 0.55)
    } else {
        ([0.25, 0.79, 0.77], [1., 0.38, 0.25], (f - 0.55) / 0.45)
    };
    std::array::from_fn(|i| a[i] + p * (b[i] - a[i]))
}
fn css(t: f64) -> String {
    let [r, g, b] = heat(t).map(|v| (255. * v) as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

type V = [f32; 3];
#[derive(Clone, Copy)]
pub struct Face {
    pub p: [V; 4],
    pub id: usize,
}
#[derive(Clone, Copy)]
pub struct Camera {
    pub yaw: f32,
    pub tilt: f32,
    pub zoom: f32,
}
impl Camera {
    pub fn preset(view: u8) -> Self {
        let (yaw, tilt, zoom) = match view {
            1 => (0., 0.04, 1.0),
            2 => (0.83, 0.19, 1.14),
            _ => (0.52, 0.23, 1.0),
        };
        Self { yaw, tilt, zoom }
    }
    pub fn faces(self, aspect: f32) -> Vec<Face> {
        let mut mesh = vec![];
        let mut quad = |p: [V; 4], id| mesh.push(Face { p, id });
        quad(
            [
                [-2., -1.3, 0.],
                [-2., -1.3, 2.5],
                [2., -1.3, 2.5],
                [2., -1.3, 0.],
            ],
            5,
        );
        let mut front = |x: f32, y: f32, x2: f32, y2: f32, id| {
            quad([[x, y, 0.], [x, y2, 0.], [x2, y2, 0.], [x2, y, 0.]], id)
        };
        front(-2., -1.3, 1.82, -0.65, 3);
        front(-2., 0.93, 1.82, 1.34, 3);
        front(-2., -0.65, -1.47, 0.93, 3);
        front(0.93, -0.65, 1.82, 0.93, 3);
        front(1.82, -1.3, 2., 1.34, 4);
        front(-1.47, -0.65, 0.93, -0.54, 2);
        front(-1.47, 0.82, 0.93, 0.93, 2);
        front(-1.47, -0.54, -1.36, 0.82, 2);
        front(0.82, -0.54, 0.93, 0.82, 2);
        front(-0.31, -0.54, -0.23, 0.82, 2);
        for (l, r) in [(-1.36, -0.31), (-0.23, 0.82)] {
            front(l, -0.54, r, -0.46, 1);
            front(l, 0.74, r, 0.82, 1);
            front(l, -0.46, l + 0.08, 0.74, 1);
            front(r - 0.08, -0.46, r, 0.74, 1);
            front(l + 0.08, -0.46, r - 0.08, 0.74, 0);
        }
        quad(
            [
                [2., -1.3, 0.],
                [2., 1.34, 0.],
                [2., 1.34, 0.18],
                [2., -1.3, 0.18],
            ],
            4,
        );
        quad(
            [
                [2., -1.3, 0.18],
                [2., 1.34, 0.18],
                [2., 1.34, 2.5],
                [2., -1.3, 2.5],
            ],
            3,
        );
        let (sy, cy) = self.yaw.sin_cos();
        let (st, ct) = self.tilt.sin_cos();
        let scale = self.zoom * (aspect / 1.28).min(1.0);
        for face in &mut mesh {
            face.p = face.p.map(|[x, y, z]| {
                let z = z - 0.62;
                let x = x + 0.10;
                let y = y + 0.05;
                let rx = x * cy + z * sy;
                let rz = z * cy - x * sy;
                let ry = y * ct - rz * st;
                let z2 = y * st + rz * ct;
                let dist = 6.0 - z2;
                [
                    rx * 2.50 * scale / (aspect * dist),
                    ry * 2.50 * scale / dist,
                    dist,
                ]
            });
        }
        // The three room planes have shared edges. Floor first; room walls are
        // visible from the inside for all allowed yaw/tilt angles.
        mesh
    }
}

pub fn pick(faces: &[Face], x: f32, y: f32) -> Option<usize> {
    faces
        .iter()
        .rev()
        .filter(|f| f.id < 5)
        .find(|f| {
            let cross = |a: V, b: V| (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]);
            let signs = std::array::from_fn::<_, 4, _>(|i| cross(f.p[i], f.p[(i + 1) % 4]));
            signs.iter().all(|&v| v >= 0.) || signs.iter().all(|&v| v <= 0.)
        })
        .map(|f| f.id)
}

pub fn flat(now: [Reading; 5], a: Option<[Reading; 5]>) -> String {
    let mut s = String::from(
        r##"<svg viewBox="0 0 380 155" aria-label="방 2D 단면"><defs><pattern id="drops" width="12" height="10" patternUnits="userSpaceOnUse"><ellipse cx="3" cy="4" rx="1.3" ry="2" fill="#def3ff" opacity=".8"/></pattern><pattern id="spots" width="9" height="13" patternUnits="userSpaceOnUse"><circle cx="4" cy="5" r="1.5" fill="#152721"/></pattern></defs>"##,
    );
    for (id, path) in [
        (3, "M32 17H333V136H32Z"),
        (4, "M318 17H348V136H318Z"),
        (2, "M82 36H275V114H82Z"),
        (1, "M90 44H267V106H90Z"),
        (0, "M97 50H260V100H97Z"),
    ] {
        let r = now[id];
        s.push_str(&format!(
            r##"<path data-part="{id}" d="{path}" fill="{}" stroke="#101e31"/>"##,
            css(r.temp)
        ));
        if r.wet || r.mold {
            s.push_str(&format!(
                r#"<path data-part="{id}" d="{path}" fill="url(#{})"/>"#,
                if r.wet { "drops" } else { "spots" }
            ));
        }
        if let Some(prev) = a {
            s.push_str(&format!(r#"<path data-part="{id}" d="{path}" fill="none" stroke="{}" stroke-width="4" stroke-dasharray="3 3"/>"#,css(prev[id].temp)));
        }
    }
    s.push_str("</svg>");
    s
}

pub fn fail(message: &str) -> JsValue {
    JsValue::from_str(message)
}
