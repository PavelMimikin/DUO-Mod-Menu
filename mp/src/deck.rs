// SPDX-License-Identifier: GPL-3.0-or-later
// Native Command Deck. All controls refer to the existing game handlers, never JS simulations.
const DECK_PAGES: &[&str] = &["duo_cheats","duo_health","duo_signals","duo_story","duo_hero","duo_world","duo_time","duo_sky","duo_city","duo_garage","garage_options","duo_service","duo_routes","duo_interface","duo_speed","duo_style","duo_storage"];
fn deck_item(page:&str,item:&MenuItem)->bool {
    DECK_PAGES.contains(&page) && item.id.starts_with("d_")
        && !matches!(item.id.as_str(),"d_preview_once"|"d_mode")
        && matches!(item.kind,MenuItemKind::Action|MenuItemKind::Toggle{..}|MenuItemKind::Choice{..})
}
fn deck_chord_name(vk:u32)->String {
    let mut name=String::new();
    if vk&0x100!=0 {name.push_str("Ctrl+");}
    if vk&0x200!=0 {name.push_str("Alt+");}
    if vk&0x400!=0 {name.push_str("Shift+");}
    name.push_str(&vk_display_name(vk&0xff));name
}
impl MpMenuController {
    fn deck_items(&self)->Vec<(String,MenuItem)> {
        self.ui.menu.pages.iter().flat_map(|p|p.items.iter().filter(|i|deck_item(&p.id,i)).map(|i|(p.id.clone(),i.clone()))).collect()
    }
    fn deck_selected(&self)->Option<String> {
        let p=self.ui.menu.current_page()?;
        let i=p.selected_item()?;
        deck_item(&p.id,i).then(||i.id.clone())
    }
    fn deck_active(&self,i:&MenuItem)->bool {
        let d=&self.config.duo;
        match i.id.as_str(){
            "d_god"=>d.god,"d_armor"=>d.armor,"d_regen"=>d.regen,"d_car_god"=>d.car_god,"d_fuel_auto"=>d.auto_fuel,
            "d_ready"=>crate::duo_state::ready(),"d_marks"=>self.config.nameplates,"d_radar"=>self.config.player_blips,
            "d_pings"=>d.pings,"d_chime"=>d.chime,"d_meter"=>d.speed,"d_autosave"=>d.autosave,
            _=>matches!(i.kind,MenuItemKind::Toggle{value:true,..})
        }
    }
    fn deck_sync(&mut self) {
        let mut labels=std::collections::BTreeMap::new();
        for (_,i) in self.deck_items(){
            let name=if self.feature_binding.as_deref()==Some(&i.id) {"Нажмите клавишу".into()}
                else if let Some(&v)=self.config.feature_binds.get(&i.id){deck_chord_name(v)}
                else {"+ Bind".into()};
            labels.insert(i.id.clone(),(name,self.config.feature_favorites.contains(&i.id)));
        }
        let style=self.config.deck_style.min(2);
        if self.ui.menu.feature_labels!=labels || self.ui.menu.deck_style!=style {
            self.ui.with_menu_mut(|m|{m.feature_labels=labels;m.deck_style=style;});
        }
    }
    fn deck_refresh(&mut self) {
        let filter=self.deck_filter.min(3);
        let mut rows=vec![
            MenuItem::choice("deck_filter","Показать",vec!["Все".into(),"Избранное".into(),"С биндами".into(),"Активные".into()],filter),
            MenuItem::choice("deck_style","Вид меню",vec!["Deck".into(),"Compact".into(),"Узкий".into()],self.config.deck_style.min(2) as usize),
            MenuItem::label("deck_help","F6 — назначить клавишу", "F7 — избранное"),
        ];
        for (page,i) in self.deck_items(){
            let fav=self.config.feature_favorites.contains(&i.id);
            let bind=self.config.feature_binds.get(&i.id).copied();
            if (filter==1&&!fav)||(filter==2&&bind.is_none())||(filter==3&&!self.deck_active(&i)){continue;}
            let title=self.ui.menu.page(&page).map(|p|p.title.as_str()).unwrap_or("");
            rows.push(MenuItem::action(format!("deck_open:{}",i.id),format!("{}{}",if fav{"* "}else{""},i.label))
                .with_detail(format!("{} · {}",title,bind.map(deck_chord_name).unwrap_or_else(||"Без бинда".into()))));
        }
        if rows.len()==3 {rows.push(MenuItem::label("deck_empty","Нет функций в этом фильтре",""));}
        self.ui.with_menu_mut(|m|if let Some(p)=m.page_mut("duo_deck"){
            let prev=p.selected_item().map(|i|i.id.clone());p.items=rows;
            p.selected=prev.and_then(|id|p.items.iter().position(|i|i.id==id)).unwrap_or(0);
            p.sync_scroll();
        });
        self.deck_sync();
    }
    fn deck_open(&mut self,id:&str,fx:&mut MenuSideEffects){
        if let Some((page,_))=self.deck_items().into_iter().find(|(_,i)|i.id==id){
            self.ui.with_menu_mut(|m|{m.push_page(&page);});
            self.apply_action(UiAction::PageChanged(page.clone()),fx);
            self.ui.with_menu_mut(|m|if let Some(p)=m.page_mut(&page){if let Some(n)=p.items.iter().position(|i|i.id==id){p.selected=n;p.sync_scroll();}});
        }
    }
    fn deck_key_reserved(&mut self,vk:u32)->bool{
        let base=vk&0xff;
        matches!(base,0x71|0x75|0x76|0x1B) || BindTarget::ALL.into_iter().any(|t|*t.slot(&mut self.config)&0xff==base)
          || [self.config.skeleton_probe_key,self.config.mirror_model_key,self.config.skeleton_dump_key].contains(&base)
    }
    fn finish_feature_binding(&mut self,vk:Option<u32>)->MenuSideEffects{
        let mut fx=MenuSideEffects::default();
        let Some(id)=self.feature_binding.take() else{return fx};
        let now=std::time::Instant::now();
        match vk {
            None=>{self.config.feature_binds.remove(&id);fx.save_config=true;},
            Some(k) if k<=0x7fe && crate::input::is_bindable_vk(k&0xff) && !self.deck_key_reserved(k)
              && !self.config.feature_binds.iter().any(|(other,v)|other!=&id&&*v==k)=>{
                self.config.feature_binds.insert(id,k);fx.save_config=true;
            }
            _=>crate::toasts::push(crate::toasts::ToastKind::Warn,"Клавиша занята или недоступна",now),
        }
        self.deck_sync();self.refresh_hud();fx
    }
    pub(crate) fn deck_edit(&mut self,bind:bool,fx:&mut MenuSideEffects){
        let Some(id)=self.deck_selected() else{return};
        if bind {self.feature_binding=Some(id);}
        else {if !self.config.feature_favorites.remove(&id){self.config.feature_favorites.insert(id);}fx.save_config=true;}
        self.deck_sync();self.refresh_hud();
    }
    pub(crate) fn is_feature_binding(&self)->bool{self.feature_binding.is_some()}
    pub(crate) fn deck_pressed(&self)->std::collections::BTreeSet<String>{
        if !crate::input::foreground_is_our_process(){return Default::default();}
        let mods=(if crate::input::key_down(0x11){0x100}else{0})|(if crate::input::key_down(0x12){0x200}else{0})|(if crate::input::key_down(0x10){0x400}else{0});
        self.config.feature_binds.iter().filter(|(_,vk)|(**vk&0x700)==mods&&crate::input::key_down((**vk&0xff)as i32)).map(|(id,_)|id.clone()).collect()
    }
    pub(crate) fn deck_execute(&mut self,id:&str,fx:&mut MenuSideEffects){
        let Some((page,item))=self.deck_items().into_iter().find(|(_,i)|i.id==id) else{return};
        // Explicit scope checks are required because a hotkey works with the menu closed.
        let offline=!self.session.is_connected()&&!self.session.is_connecting()&&!self.host.active;
        if matches!(page.as_str(),"duo_cheats"|"duo_health")&&!offline{return;}
        if matches!(page.as_str(),"duo_story"|"duo_world"|"duo_time"|"duo_sky"|"duo_city")&&!self.duo_host(){return;}
        if matches!(page.as_str(),"duo_signals"|"duo_hero")&&!self.duo_live(){return;}
        if self.session.is_connecting(){return;}
        if let Some(&k)=self.config.feature_binds.get(id){if self.deck_key_reserved(k){return;}}
        match item.kind{
            MenuItemKind::Action=>self.duo_action(id,fx),
            MenuItemKind::Toggle{..}=>{
                let v=!self.deck_active(&item);
                self.duo_setting(id,v as usize,fx);self.set_toggle_value(&page,id,v);
            }
            MenuItemKind::Choice{options,selected} if !options.is_empty()=>{
                let n=(selected+1)%options.len();
                self.duo_setting(id,n,fx);
                self.ui.with_menu_mut(|m|if let Some(p)=m.page_mut(&page){if let Some(i)=p.items.iter_mut().find(|i|i.id==id){if let MenuItemKind::Choice{selected,..}=&mut i.kind{*selected=n;}}});
            }
            _=>{}
        }
        self.refresh_hud();
    }
}
