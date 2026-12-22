use super::*;
use egui::{pos2,vec2,Color32,Rect};
#[test]
fn preview(){
for tab in [ActiveTab::Magnetic,ActiveTab::Mouse,ActiveTab::Audio,ActiveTab::Lighting,ActiveTab::AdvancedKeys,ActiveTab::InputLab,ActiveTab::Profiles,ActiveTab::System]{
let ctx=egui::Context::default(); apply_theme(&ctx);
let mut app=VirgoProApp::with_state(Default::default(),None,mpsc::channel().0,mpsc::channel().1,HashSet::from([17]),String::new());
app.active_tab=tab;app.studio.show_mic=true;
app.audio_snapshot.render_endpoints.push(crate::audio_engine::AudioEndpointSnapshot{id:"l80".into(),name:"Alto-falantes (L80)".into(),is_capture:false,is_default:true,is_l80:true,volume_percent:68.,muted:false,channel_count:2,left_percent:68.,right_percent:68.,peak_level:0.56,sample_rate_hz:48000,bits_per_sample:16,hardware_controls:vec![],hardware_agc:Some(true)});
app.connected=true;app.mouse_connected=true;
app.mouse_status="USB".into();app.mouse_info.online=true;
for i in app.key_travels.chunks_mut(10){i[0]=20;}
let (w,h)=if std::env::var("SMALL").is_ok(){(1080usize,680usize)}else{(1340,860)};
let mut tex=std::collections::HashMap::new();
for frame in 0..3{
let out=ctx.run(egui::RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(w as f32,h as f32))),..Default::default()},|ctx|app.workspace(ctx));
for (id,d) in out.textures_delta.set{
let data:Vec<_>=match &d.image{egui::ImageData::Font(f)=>f.srgba_pixels(None).collect(),egui::ImageData::Color(c)=>c.pixels.clone()};
if let Some([x,y])=d.pos{let (size,img):&mut ([usize;2],Vec<Color32>)=tex.get_mut(&id).unwrap();for (j,c) in data.chunks(d.image.width()).enumerate(){let off=(j+y)*size[0]+x;img[off..off+c.len()].copy_from_slice(c);}}else{tex.insert(id,(d.image.size(),data));}
}
if frame<2{continue}
let mut rgb=vec![0u8;w*h*3];
for job in ctx.tessellate(out.shapes,1.){
let egui::epaint::Primitive::Mesh(m)=job.primitive else{continue};
let (size,img)=&tex[&m.texture_id];
for t in m.indices.chunks_exact(3){
let [a,b,c]=[t[0],t[1],t[2]].map(|k|m.vertices[k as usize]);
let bb=Rect::from_points(&[a.pos,b.pos,c.pos]).intersect(job.clip_rect);
let v=b.pos-a.pos;let u=c.pos-a.pos;let det=v.x*u.y-u.x*v.y;if det.abs()<0.0001{continue}
for y in bb.min.y.max(0.) as usize..(bb.max.y.ceil() as usize).min(h){for x in bb.min.x.max(0.) as usize..(bb.max.x.ceil() as usize).min(w){
let q=pos2(x as f32+0.5,y as f32+0.5)-a.pos;let i=(q.x*u.y-q.y*u.x)/det;let j=(q.y*v.x-q.x*v.y)/det;let k=1.-i-j;if i<0.||j<0.||k<0.{continue}
let uv=a.uv+(b.uv-a.uv)*i+(c.uv-a.uv)*j;
let tx=img[((uv.x*size[0] as f32) as usize).min(size[0]-1)+((uv.y*size[1] as f32) as usize).min(size[1]-1)*size[0]];
let ch=|n:usize|(a.color[n] as f32*k+b.color[n] as f32*i+c.color[n] as f32*j)*tx[n] as f32/255.;
let alpha=1.-ch(3)/255.;for n in 0..3{let dst=&mut rgb[(y*w+x)*3+n];*dst=(*dst as f32*alpha+ch(n)) as u8;}
}}
}}
std::fs::write(format!("target/{tab:?}.rgb"),rgb).unwrap();
}
}
}