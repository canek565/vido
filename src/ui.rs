use super::*;
fn rgb(n: u32) -> Color32 {
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}
pub fn fonts(ctx: &Context) {
    let mut d = FontDefinitions::default();
    for (key, file, family) in [
        ("body", "segoeui.ttf", FontFamily::Proportional),
        ("bold", "segoeuib.ttf", FontFamily::Name("bold".into())),
    ] {
        let mut list = d.families[&FontFamily::Proportional].clone();
        if let Ok(bytes) = fs::read(
            PathBuf::from(std::env::var_os("WINDIR").unwrap_or_default())
                .join("Fonts")
                .join(file),
        ) {
            d.font_data
                .insert(key.into(), FontData::from_owned(bytes).into());
            list.insert(0, key.into());
        }
        d.families.insert(family, list);
    }
    ctx.set_fonts(d);
}
fn bold(n: f32) -> FontId {
    FontId::new(n, FontFamily::Name("bold".into()))
}
fn scene(p: &Painter, r: Rect, bg: Color32, a: Color32, light: bool) {
    let c = r.right_top() + vec2(-r.width() * 0.21, 117.);
    let ink = if light { rgb(0xff955f) } else { rgb(0xffbd9e) };
    let sky = mix(bg, a, if light { 0.32 } else { 0.48 });
    for i in (1..=65).rev() {
        let t = i as f32 / 65.;
        p.circle_filled(c, 300. * t, mix(bg, sky, (1. - t).powi(2)));
    }
    for i in 0..65 {
        let x = r.right() - ((i * 137) % 420) as f32;
        let y = r.top() + ((i * 41) % 132) as f32;
        p.circle_filled(
            pos2(x, y),
            if i % 7 == 0 { 1.35 } else { 0.75 },
            mix(bg, Color32::WHITE, 0.55),
        );
    }
    for i in (0..30).rev() {
        p.circle_filled(
            c,
            33. + i as f32 * 1.6,
            mix(sky, ink, 0.34 * (1. - i as f32 / 30.)),
        );
    }
    p.circle_filled(c, 33., ink);
    for j in 0..4 {
        let mut mesh = Mesh::default();
        for i in 0..=180 {
            let u = i as f32 / 180.;
            let x = r.left() + r.width() * u;
            let k = j as f32;
            let dx = x - c.x;
            let y = c.y
                + 12.
                + k * 16.
                + (dx / 55. + k * 2.1).sin() * 16.
                + (dx / 23. + k).cos() * 5.
                + (dx / 9. + k).sin() * 2.
                + (dx / 3.).cos();
            let tint = mix(bg, a, ((u - 0.36) * 3.).clamp(0., 1.) * (0.81 - k * 0.19));
            mesh.colored_vertex(pos2(x, y), tint);
            mesh.colored_vertex(pos2(x, r.bottom()), bg);
            if i > 0 {
                let n = i * 2;
                mesh.add_triangle(n - 2, n - 1, n);
                mesh.add_triangle(n, n - 1, n + 1);
            }
        }
        p.add(Shape::mesh(mesh));
    }
}
fn arrow(p: &Painter, c: Pos2, color: Color32) {
    let s = Stroke::new(2.0f32, color);
    p.line_segment([c - vec2(0., 9.), c + vec2(0., 3.)], s);
    p.add(Shape::line(
        vec![c + vec2(-5., -2.), c + vec2(0., 3.), c + vec2(5., -2.)],
        s,
    ));
    p.add(Shape::line(
        vec![
            c + vec2(-8., 4.),
            c + vec2(-8., 8.),
            c + vec2(8., 8.),
            c + vec2(8., 4.),
        ],
        s,
    ));
}
impl eframe::App for Vido {
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        if self.rx.is_none() && self.queue.is_empty() {
            self.updates.install();
        }
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.tick(ctx);
        let colors = [0x8150f6, 0x008579, 0xcd3976, 0x3565dc].map(rgb);
        let a = colors[self.theme];
        let light = self.theme == 3;
        let [bg, panel, field, fg, sub, line] = if light {
            [0xeef3fd, 0xffffff, 0xf3f6fd, 0x162443, 0x536480, 0xd6deed]
        } else {
            [0x0e0f19, 0x1b1c2b, 0x11121e, 0xf7f6ff, 0xabaec6, 0x35374e]
        }
        .map(rgb);
        let hi = mix(a, Color32::WHITE, if light { 0. } else { 0.47 });
        let mut v = if light {
            Visuals::light()
        } else {
            Visuals::dark()
        };
        v.selection.bg_fill = a;
        v.override_text_color = Some(fg);
        v.window_fill = panel;
        v.extreme_bg_color = field;
        v.widgets.inactive.bg_fill = field;
        v.widgets.inactive.weak_bg_fill = field;
        v.widgets.hovered.weak_bg_fill = mix(panel, a, 0.25);
        for w in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
        ] {
            w.corner_radius = 10.into();
            w.bg_stroke = Stroke::new(1.0f32, line);
            w.fg_stroke.color = fg;
        }
        ctx.set_visuals(v);
        CentralPanel::default().frame(Frame::new().fill(bg)).show(ctx,|ui|{
 let screen=ui.max_rect();let width=(screen.width()-64.).min(850.);
 let left=screen.center().x-width/2.;
 let p=ui.painter().clone();
 scene(&p,Rect::from_min_size(screen.min,vec2(screen.width(),245.)),bg,a,light);
 let top=screen.top()+39.;
 let logo=pos2(left+18.,top);
 p.rect_filled(Rect::from_center_size(logo,vec2(36.,36.)),11,a);arrow(&p,logo,Color32::WHITE);
 p.text(logo+vec2(29.,-2.),Align2::LEFT_CENTER,"Vido",bold(27.),fg);
 self.updates.draw(ui,Rect::from_min_size(pos2(left+124.,top-14.),vec2(137.,28.)),sub,self.rx.is_none()&&self.queue.is_empty()&&self.url.is_empty());let end=left+width;
 let folder_rect=Rect::from_center_size(pos2(end-77.,top),vec2(154.,36.));
 let resp=ui.interact(folder_rect,Id::new("folder"),Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
 p.rect_filled(folder_rect,11,if resp.hovered(){mix(panel,a,0.25)}else{panel});
 p.rect_stroke(folder_rect,11,Stroke::new(1.0f32,line),StrokeKind::Inside);
 let f=folder_rect.left_center()+vec2(23.,0.);
 p.rect_stroke(Rect::from_center_size(f,vec2(17.,12.)),2,Stroke::new(1.6_f32,hi),StrokeKind::Middle);
 p.line_segment([f+vec2(-7.,-8.),f+vec2(-1.,-8.)],Stroke::new(2.0f32,hi));
 p.text(f+vec2(17.,-1.),Align2::LEFT_CENTER,"Папка загрузок",FontId::proportional(14.),fg);
 if resp.clicked(){let _=fs::create_dir_all(folder());let _=Command::new("explorer.exe").arg(folder()).spawn();}
 for (i,&color) in colors.iter().enumerate(){
 let c=pos2(end-265.+i as f32*27.,top);
 let b=ui.interact(Rect::from_center_size(c,vec2(26.,28.)),Id::new(("theme",i)),Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(["Сирень","Мята","Роза","Светлая"][i]);
 p.circle_filled(c,8.,color);
 if i==self.theme||b.hovered(){p.circle_stroke(c,11.,Stroke::new(1.5_f32,fg));}
 if b.clicked(){self.theme=i;self.persist();ctx.request_repaint();}
 }
 p.text(pos2(left,top+66.),Align2::LEFT_CENTER,"Скачать по ссылке",bold(if width<590.{29.}else{35.}),fg);
 p.text(pos2(left,top+104.),Align2::LEFT_CENTER,"YouTube, TikTok, Instagram, Reddit и другие",FontId::proportional(15.),sub);
 ui.scope_builder(UiBuilder::new().max_rect(Rect::from_min_max(pos2(left,top+140.),pos2(end,screen.bottom()-16.))),|ui|{
 ui.spacing_mut().item_spacing=vec2(12.,12.);
 ui.style_mut().override_font_id=Some(FontId::proportional(15.));
 Frame::new().fill(panel).corner_radius(20).stroke(Stroke::new(1.0f32,line)).inner_margin(18).show(ui,|ui|{
 ui.set_width(width-38.);
 let mut enter=false;
 Frame::new().fill(field).corner_radius(12).stroke(Stroke::new(1.0f32,line)).inner_margin(7).show(ui,|ui|{
 ui.horizontal(|ui|{
 ui.add_space(6.);
 let res=ui.add_sized([ui.available_width()-120.,38.],TextEdit::singleline(&mut self.url).frame(false).vertical_align(Align::Center).hint_text(RichText::new("Вставьте ссылку на видео").color(sub)).font(FontId::proportional(16.)));
 enter=res.lost_focus()&&ui.input(|i|i.key_pressed(Key::Enter));
 if ui.add_sized([108.,38.],Button::new(RichText::new("Вставить").color(hi).font(bold(14.))).fill(mix(panel,a,0.16)).stroke(Stroke::NONE)).clicked(){
 if let Ok(s)=arboard::Clipboard::new().and_then(|mut b|b.get_text()){self.url=s.trim().into();res.request_focus();}
 }
 });
 });
 ui.horizontal(|ui|{
 ui.spacing_mut().interact_size.y=48.;ui.spacing_mut().button_padding.x=16.;
 let before=self.q;
 ComboBox::from_id_salt("quality").width((width*0.34).max(195.)).selected_text(QUAL[self.q]).show_ui(ui,|ui|{
 ui.spacing_mut().interact_size.y=29.;for(i,s)in QUAL.iter().enumerate(){ui.selectable_value(&mut self.q,i,*s);}
 });
 if self.q!=before{self.persist();}
 let label=if self.rx.is_some(){"Добавить в очередь"}else if self.q==8{"Скачать MP3"}else{"Скачать видео"};
 let (r,b)=ui.allocate_exact_size(vec2(ui.available_width(),48.),Sense::click());
 let b=b.on_hover_cursor(CursorIcon::PointingHand);
 let t=ctx.animate_bool(b.id,b.hovered());
 p.rect_filled(r,12,mix(a,Color32::WHITE,t*0.14));
 let title=p.layout_no_wrap(label.into(),bold(17.),Color32::WHITE);
 arrow(&p,r.center()-vec2(title.size().x/2.+6.,0.),Color32::WHITE);
 p.galley(r.center()-title.size()/2.+vec2(14.,-1.),title,Color32::WHITE);
 if b.clicked()||enter{
 let url=self.url.trim();
 if url.starts_with("https://")||url.starts_with("http://"){self.queue.push_back((url.into(),self.q));self.url.clear();self.error.clear();self.persist();ctx.request_repaint();}
 else{self.error="Вставьте ссылку, которая начинается с https:// или http://".into();}
 }
 });
 if !self.error.is_empty(){ui.add(Label::new(RichText::new(&self.error).color(if light{rgb(0xb1214a)}else{rgb(0xff93aa)})).truncate()).on_hover_text(&self.error);}
 else if !self.status.is_empty(){
 ui.horizontal(|ui|{if self.rx.is_some(){ui.spinner();}ui.label(RichText::new(&self.status).color(sub));if !self.queue.is_empty(){ui.label(format!("В очереди: {}",self.queue.len()));}});
 if let Some(percent)=self.status.split_once('%').and_then(|(n,_)|n.trim().parse::<f32>().ok()){ui.add(ProgressBar::new(percent/100.).fill(a).desired_height(5.));}
 }
 });
 ui.add_space(9.);
 ui.horizontal(|ui|{
 ui.label(RichText::new("История загрузок").font(bold(20.)));
 if !self.history.is_empty(){
 ui.label(RichText::new(self.history.len().to_string()).color(hi));
 ui.with_layout(Layout::right_to_left(Align::Center),|ui|{if ui.add(Button::new(RichText::new("Очистить список").color(sub)).frame(false)).clicked(){self.history.clear();self.persist();}});
 }
 });
 if self.history.is_empty(){
 let (r,_)=ui.allocate_exact_size(vec2(width,ui.available_height().min(162.).max(62.)),Sense::hover());
 let c=r.center();if r.height()>100.{
 p.circle_filled(c-vec2(0.,22.),25.,mix(bg,a,0.15));
 p.circle_stroke(c-vec2(0.,22.),11.,Stroke::new(1.7_f32,hi));
 p.add(Shape::line(vec![c+vec2(0.,-29.),c+vec2(0.,-22.),c+vec2(5.,-19.)],Stroke::new(1.7_f32,hi)));
 }
 p.text(c+vec2(0.,if r.height()>100.{24.}else{0.}),Align2::CENTER_CENTER,"Здесь появятся скачанные файлы",FontId::proportional(15.),sub);
 }
 ScrollArea::vertical().show(ui,|ui|{for path in &self.history{
 Frame::new().fill(panel).corner_radius(13).inner_margin(12).show(ui,|ui|{ui.horizontal(|ui|{
 let ext=path.extension().unwrap_or_default().to_string_lossy().to_uppercase();
 let (r,_)=ui.allocate_exact_size(vec2(52.,34.),Sense::hover());
 p.rect_filled(r,8,mix(panel,a,0.16));p.text(r.center(),Align2::CENTER_CENTER,ext,bold(12.),hi);
 let name=path.file_stem().unwrap_or_default().to_string_lossy();
 ui.add_sized([ui.available_width()-108.,34.],Label::new(name.as_ref()).truncate()).on_hover_text(name.as_ref());
 if ui.add_sized([96.,34.],Button::new("Показать")).clicked(){let _=Command::new("explorer.exe").arg("/select,").arg(path).spawn();}
 });});
 }});
 });
 });
    }
}
