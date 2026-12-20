slint::slint! {
#[edition = "1.19"]
import { ListView } from "std-widgets.slint";
export struct Scheme { name:string, base:color, surface:color, accent:color, ink:color, secondary:color, title:color, edge:color, listink:color, inverse:color, field:color, fieldink:color, fieldedge:color, wheel:color, wheelink:color, rim:color, hub:color, hubink:color, track:color, bar:color, knob:color, start:color, middle:color, end:color }
export global Palette {
    in property <[Scheme]> choices;
    in-out property <int> index;
    out property <Scheme> p: choices[index];
}
component Key inherits Rectangle {
    in property <string> label;
    in property <bool> lit;
    in property <bool> plain;
    callback tap();
    in property <string> symbol;
    in property <bool> menuitem;
    in property <bool> hub;
    border-radius: hub ? self.height / 2 : 5px;
    border-width: plain || hub ? 0px : 1px;border-color:Palette.p.rim;
    background: hub ? Palette.p.hub : lit ? Palette.p.accent : plain ? transparent : Palette.p.wheel;

    if root.symbol != "" : Path {x:root.menuitem ? 121px : (parent.width - 15px)/2;y:(parent.height - 15px)/2;width:15px;height:15px;fill:root.hub ? Palette.p.hubink : root.lit ? Palette.p.inverse : Palette.p.wheelink;commands:root.symbol;}
    Text { x:root.menuitem ? 144px : 0px;width:root.menuitem ? 160px : parent.width; text: root.label; color: root.lit ? Palette.p.inverse : Palette.p.wheelink; font-size: root.menuitem ? 15px : 13px; font-weight: root.menuitem ? 500 : 600; horizontal-alignment: root.menuitem ? left : center; vertical-alignment: center; }
    touch := TouchArea {mouse-cursor: pointer; clicked => {root.tap();}}
}
component Rail inherits Rectangle {
    in property <float> fraction;
    callback change(float);
    in property <bool> volume-control;
    callback step(bool);
    Rectangle { y: (parent.height - 4px)/2; height: 2px; background: Palette.p.track; border-radius: 2px;
        Rectangle { x: 0px; width: parent.width * root.fraction; background: Palette.p.bar; border-radius: 2px; }
        Rectangle { x: parent.width * root.fraction - 6px; y: -5px; width:12px; height:12px; border-radius:6px; background:Palette.p.knob; }
    }
    t := TouchArea { y:root.volume-control ? 7px : 0px;height:root.volume-control ? 14px : parent.height; mouse-cursor: pointer; scroll-event(e)=>{if root.volume-control && e.delta-y != 0px {root.step(e.delta-y > 0px);return accept;}return reject;} moved => { if self.pressed {root.change(clamp(self.mouse-x / self.width,0,1));} }
        pointer-event(e) => {if e.kind == PointerEventKind.down {root.change(clamp(self.mouse-x / self.width,0,1));}}
    }
}
component Field inherits Rectangle {
    in-out property <string> value;
    in property <string> hint;
    in property <bool> secret;
    in property <bool> search;
    if root.search : Rectangle { x:10px;y:9px;width:11px;height:11px;border-radius:6px;border-width:2px;border-color:Palette.p.fieldink;
        Path {x:8px;y:8px;width:6px;height:6px;stroke:Palette.p.fieldink;stroke-width:2px;commands:"M 0 0 L 6 6";}
    }
    callback edited();
    callback submit();
    background:root.search ? transparent : Palette.p.field;border-radius:6px;border-color:edit.has-focus ? Palette.p.accent : Palette.p.fieldedge;border-width:root.search ? 0px : 1px;
    if root.value == "" : Text {x:root.search ? 30px : 10px;text:root.hint;color:Palette.p.fieldink;vertical-alignment:center;font-size:13px;}
    edit := TextInput {x:root.search ? 30px : 10px;width:parent.width - self.x - 10px;height:parent.height;vertical-alignment:center;color:Palette.p.fieldink;font-size:14px;single-line:true;text <=> root.value;input-type:root.secret ? password : text;key-pressed(event)=>{if root.search && event.text == Key.Escape { self.clear-focus(); root.value=""; root.edited();return accept;}return reject;}edited=>{root.edited();}accepted=>{root.submit();}}
}
export component Player inherits Window {
    title: "Muuzika"; width:400px; no-frame:true; icon: green-icon ? @image-url("../zold.png") : @image-url("../fekete.png"); height:530px + extra * 1px; background:base;
    in-out property <bool> normalize;
    in-out property <int> low;
    in-out property <int> mid;
    in-out property <int> high;
    in-out property <bool> green-icon;
    in-out property <int> theme <=> Palette.index;
    in-out property <int> extra;
    property <color> base: Palette.p.base;
    property <color> surface: Palette.p.surface;
    property <color> accent: Palette.p.accent;
    default-font-family: "Segoe UI";
    in property <[string]> tracks;
    in property <int> current: -1;
    in property <bool> playing;
    in property <string> status: "No track selected";
    in property <string> elapsed: "0:00";
    in property <string> total: "0:00";
    in property <float> progress;
    in property <int> volume: 35;
    in-out property <bool> repeat;
    in-out property <bool> shuffle;
    in-out property <int> page;
    in property <int> selected: -1;
    in property <int> marker: -1;
    in-out property <string> query;
    in-out property <string> name;
    in-out property <string> endpoint;
    in-out property <string> username;
    in-out property <string> password;
    in-out property <bool> api;
    in property <string> caption;
    in property <string> notice;
    in property <string> count;
    unfocus := FocusScope {width:0px;height:0px;}
    callback action(string);
    callback choose(int);
    callback seek(float);
    callback level(int);
    changed selected => { list.content-y = min(0px,max(list.height - list.content-height, (root.page==0 ? -20px : -32px) * (root.selected - 1))); }
    callback drag-window(float, float);
    callback minimize-window();
    callback exit-window();
    Rectangle {x:0px;y:0px;width:root.width;height:30px;background:root.base;
        Image {x:9px;y:7px;width:16px;height:16px;source:root.icon;}
        Text {x:31px;width:195px;height:30px;text:"Muuzika";color:Palette.p.ink;font-size:12px;vertical-alignment:center;}
        title-drag := TouchArea {
            x:0px; y:0px; width:308px; height:30px;
            clicked => { unfocus.focus(); }
            moved => {
                if self.pressed {
                    root.drag-window((self.mouse-x - self.pressed-x) / 1px,
                                     (self.mouse-y - self.pressed-y) / 1px);
                }
            }
        }
        Rectangle {x:308px;width:46px;height:30px;
            Rectangle {x:18px;y:15px;width:10px;height:1px;background:Palette.p.ink;}
            TouchArea {clicked=>{root.minimize-window();}}
        }
        Rectangle {x:354px;width:46px;height:30px;
            Path {x:18px;y:10px;width:10px;height:10px;stroke:Palette.p.ink;stroke-width:1px;commands:"M0 0 L10 10 M0 10 L10 0";}
            TouchArea {clicked=>{root.exit-window();}}
        }
    }
    Rectangle {x:0px;y:30px;width:root.width;height:root.height - 30px;
    Rectangle { x:5px; y:5px; width:390px; height:root.height - 40px; border-radius:16px; background:root.base;  border-width:1px; border-color:Palette.p.edge; }

    TouchArea {clicked=>{unfocus.focus();root.action("clear");}}
    if root.page!=0 : Key {x:19px;y:16px;width:34px;height:30px;symbol:"M0 7 L7 0 L9 2 L5 6 H16 V9 H5 L9 13 L7 15 Z";tap=>{root.action(root.page==3 || root.page==6 ? "settings" : root.page==2 ? "library" : root.page==5 ? "menu" : "player");}}
    Text {x:115px;width:170px;horizontal-alignment:center;y:14px;height:32px;text:root.page==1 ? "Library" : root.page==2 ? "Playlists" : root.page==3 ? "Server" : root.page>=5 ? "Settings" : "Muuzika";font-size:19px;font-weight:600;color:Palette.p.ink;}
    if root.page==1 : Key {x:285px;y:16px;width:96px;height:31px;label:"Playlists";tap=>{root.action("lists");}}
    if root.page==0 : Key {x:306px;y:56px;width:34px;height:30px;symbol:"M6 0 H8 V6 H14 V8 H8 V14 H6 V8 H0 V6 H6 Z";tap=>{root.action("add");}}
    if root.page==0 : Key {x:347px;y:56px;width:34px;height:30px;symbol:"M4 13 C-1 13 -1 6 3 6 C4 -1 12 -1 13 5 C19 5 19 13 14 13 Z";tap=>{root.action("quick");}}
    if root.page < 2 : Rectangle {x:19px;y:54px;width:root.page==0 ? 278px : 362px;height:34px;background:Palette.p.field;border-radius:7px;border-width:1px;border-color:Palette.p.edge;
        Field {x:0px;y:0px;width:parent.width - 104px;height:34px;search:true;value <=> root.query;hint:"";edited=>{root.action("filter");}submit=>{root.action("forward");}}
        Text {x:parent.width - 105px;width:51px;text:root.query=="" ? "" : root.count;horizontal-alignment:center;vertical-alignment:center;color:Palette.p.fieldink;font-size:12px;overflow:elide;}
        for arrow[i] in ["M0 5 L5 0 L10 5","M0 0 L5 5 L10 0"] : Rectangle {x:parent.width - 54px+i*26px;width:26px;height:34px;
            Path {x:8px;y:14px;width:10px;height:5px;commands:arrow;stroke:Palette.p.fieldink;stroke-width:2px;}
            t:=TouchArea {mouse-cursor:pointer;clicked=>{root.action(i==0 ? "back" : "forward");}}
        }
    }
    if root.page==2 : Rectangle {x:19px;y:55px;width:362px;height:32px;
        Field {x:0px;width:265px;height:32px;value <=> root.name;hint:"New playlist name";submit=>{root.action("new");}}
        Key {x:273px;width:89px;height:32px;label:"Create";tap=>{root.action("new");}}
    }
    Rectangle {visible:root.page<3;x:19px;y:94px;width:362px;height:(root.page==0 ? 150px : 265px) + root.extra*1px;background:root.surface;border-radius:11px;border-color:Palette.p.edge;border-width:1px;
        if root.tracks.length==0 : Text {text:root.query!="" ? "No matches" : root.page==1 ? "Add local files or sync your server" : "Add files or choose songs in Library";font-size:14px;color:Palette.p.listink;horizontal-alignment:center;vertical-alignment:center;}
        TouchArea {clicked=>{unfocus.focus();root.action("clear");}}
        list := ListView {x:5px;y:5px;width:352px;height:parent.height - 10px;
            for song[i] in root.tracks : Rectangle {height:root.page==0 ? 20px : 32px;border-radius:3px;
                background:i==root.selected ? root.accent : transparent;
                Text {x:9px;width:34px;text:root.page==0 ? "♫" : i==root.marker ? "▶" : i+1;color:i==root.selected ? Palette.p.inverse : Palette.p.listink;vertical-alignment:center;font-size:12px;}
                Text {x:root.page==0 ? 27px : 42px;width:parent.width - self.x - 7px;text:song;overflow:elide;vertical-alignment:center;color:i==root.selected ? Palette.p.inverse : Palette.p.listink;font-size:13px;}
                hit:=TouchArea {mouse-cursor:pointer;clicked=>{root.choose(i);}}
            }
        }
    }

    if root.page==0 : Rectangle {x:0px;y:root.extra*1px;width:400px;height:500px;
    TouchArea { y:244px;height:256px;clicked=>{unfocus.focus();root.action("clear");} }
    Text {x:22px;y:247px;width:356px;height:32px;wrap:word-wrap;text:root.notice!="" ? root.notice : root.status;horizontal-alignment:center;vertical-alignment:center;overflow:elide;color:Palette.p.title;font-size:13px;font-weight:600;}
    Rail {x:29px;y:275px;width:342px;height:20px;fraction:root.progress;change(v)=>{root.seek(v);}}
    Text {x:24px;y:292px;text:root.elapsed;color:Palette.p.secondary;font-size:13px;}
    Text {x:320px;width:56px;y:292px;text:root.total;horizontal-alignment:right;color:Palette.p.secondary;font-size:13px;}
    Rectangle {x:135px;y:311px;width:130px;height:130px;border-radius:65px;background:Palette.p.wheel;border-width:1px;border-color:Palette.p.rim;
        Key {x:40px;y:6px;width:50px;height:30px;plain:true;label:"MENU";tap=>{root.action("menu");}}
        Key {x:4px;y:47px;width:32px;height:36px;plain:true;symbol:"M0 0 H2 V14 H0 Z M3 7 L14 0 V14 Z";tap=>{root.action("prev");}}
        Key {x:94px;y:47px;width:32px;height:36px;plain:true;symbol:"M12 0 H14 V14 H12 Z M11 7 L0 0 V14 Z";tap=>{root.action("next");}}
        Key {x:40px;y:40px;width:50px;height:50px;hub:true;symbol:root.playing ? "M1 0 H5 V16 H1 Z M9 0 H13 V16 H9 Z" : "M1 0 L14 8 L1 16 Z";tap=>{root.action("play");}}
        Key {x:47px;y:94px;width:36px;height:31px;plain:true;symbol:"M0 0 H12 V12 H0 Z";tap=>{root.action("stop");}}
    }
    Key {x:60px;y:361px;width:34px;height:30px;lit:root.shuffle;symbol:"M0 2 H4 L12 12 H14 V9 L18 13 L14 17 V14 H11 L3 4 H0 Z M0 12 H3 L6 8 L7 10 L4 14 H0 Z M9 5 L11 2 H14 V0 L18 3 L14 7 V4 H12 L10 7 Z";tap=>{root.shuffle = !root.shuffle;}}
    Key {x:306px;y:361px;width:34px;height:30px;lit:root.repeat;symbol:"M0 8 V3 H13 V0 L17 4 L13 8 V5 H2 V8 Z M17 9 V14 H4 V17 L0 13 L4 9 V12 H15 V9 Z";tap=>{root.repeat = !root.repeat;}}
    TouchArea {x:17px;y:451px;width:45px;height:32px;mouse-cursor:pointer;clicked=>{root.action("mute");}}
    Text {x:24px;y:458px;height:22px;text:"VOL";color:Palette.p.ink;font-size:13px;font-weight:700;vertical-alignment:center;}
    Rail {x:72px;y:455px;width:242px;height:28px;volume-control:true;step(up)=>{root.action(up ? "up" : "down");}fraction:root.volume / 100;change(v)=>{root.level(round(v*100));}}
    Text {x:326px;y:458px;width:50px;height:22px;text:root.volume + "%";horizontal-alignment:right;vertical-alignment:center;color:Palette.p.ink;font-size:14px;}

    }

    if root.page==1 || root.page==2 : Rectangle {x:19px;y:367px + root.extra*1px;width:362px;height:110px;
        Text {width:parent.width;y:0px;height:22px;text:root.caption;color:Palette.p.ink;font-size:13px;overflow:elide;horizontal-alignment:center;}
        Key {x:0px;y:30px;width:110px;height:32px;label:root.page==1 ? "+ Add files" : "Open";tap=>{root.action(root.page==1 ? "add" : "open");}}
        Key {x:120px;y:30px;width:122px;height:32px;label:root.page==1 ? "Add missing" : "Rename";tap=>{root.action(root.page==1 ? "missing" : "rename");}}
        Key {x:252px;y:30px;width:110px;height:32px;label:root.page==1 ? "Server" : "Delete";tap=>{root.action(root.page==1 ? "server" : "delete");}}
        Text {width:parent.width;y:71px;height:36px;text:root.notice!="" ? root.notice : root.page==1 ? "Click a track to add or remove it from this playlist" : "Select a list, then open it or type a new name";wrap:word-wrap;color:Palette.p.ink;font-size:13px;horizontal-alignment:center;}
    }
    if root.page==3 : Rectangle {x:20px;y:65px;width:360px;height:412px;
        Text {width:parent.width;y:0px;height:22px;text:"Nextcloud Music   /   Subsonic";color:Palette.p.ink;font-weight:600;font-size:16px;}
        Field {y:33px;width:360px;height:36px;value <=> root.endpoint;hint:"https://cloud.example.com or Subsonic URL";}
        Field {y:79px;width:360px;height:36px;value <=> root.username;hint:root.api ? "Account label (optional)" : "Username";}
        Key {x:0px;y:130px;width:175px;height:30px;lit:!root.api;label:"Music password";tap=>{root.api=false;root.password="";}}
        Key {x:185px;y:130px;width:175px;height:30px;lit:root.api;label:"API key";tap=>{root.api=true;root.password="";}}
        Field {y:176px;width:360px;height:36px;secret:true;value <=> root.password;hint:"Leave blank to reuse saved credential";}
        Text {width:parent.width;y:220px;height:62px;text:"Use the credential from Music settings. Sync updates the library. Remote tracks are fetched when played.";wrap:word-wrap;font-size:13px;color:Palette.p.ink;}
        Key {x:0px;y:296px;width:100px;height:34px;label:"Save";tap=>{root.action("save");}}
        Key {x:110px;y:296px;width:140px;height:34px;label:"Server sync";lit:true;tap=>{root.action("sync");}}
        Key {x:260px;y:296px;width:100px;height:34px;label:"Forget";tap=>{root.action("forget");}}
        Text {width:parent.width;y:345px;height:45px;text:root.notice;wrap:word-wrap;color:Palette.p.title;font-size:14px;horizontal-alignment:center;}
        Text {width:parent.width;y:396px;height:18px;text:"Muuzika 4.0.0   ·   Vibe-coded by kris";color:Palette.p.secondary;font-size:12px;horizontal-alignment:center;}
    }

    if root.page>=4 : Rectangle {x:19px;y:54px;width:362px;height:root.height - 100px;background:root.base;border-radius:10px;border-width:1px;border-color:Palette.p.edge;
        if root.page==4 : Rectangle {
            Text {y:24px;height:32px;text:"Where to?";font-size:20px;color:Palette.p.ink;horizontal-alignment:center;}
            for item[i] in ["Player","Library","Settings"] : Key {menuitem:true;symbol:i==0 ? "M0 0 L12 7 L0 14 Z" : i==1 ? "M0 0 H2 V2 H0 Z M4 0 H16 V2 H4 Z M0 6 H2 V8 H0 Z M4 6 H16 V8 H4 Z M0 12 H2 V14 H0 Z M4 12 H16 V14 H4 Z" : "M6 0 H10 L11 2 L13 1 L15 3 L14 5 L16 6 V10 L14 11 L15 13 L13 15 L11 14 L10 16 H6 L5 14 L3 15 L1 13 L2 11 L0 10 V6 L2 5 L1 3 L3 1 L5 2 Z M8 5 A3 3 0 1 0 8 11 A3 3 0 1 0 8 5 Z";x:22px;y:70px+i*64px;width:318px;height:51px;label:item;tap=>{root.action(i==0 ? "player" : i==1 ? "library" : "settings");}}
        }
        if root.page>=5 : Rectangle {
            for tab[i] in ["Audio","Style","Server"] : Key {x:14px+i*113px;y:16px;width:106px;height:32px;lit:root.page==5+i;label:tab;tap=>{root.action(i==0 ? "settings" : i==1 ? "style" : "server");}}
            if root.page==5 : Rectangle {
                Key {x:16px;y:69px;width:330px;height:36px;lit:root.normalize;label:root.normalize ? "Normalize volume    ON" : "Normalize volume    OFF";tap=>{root.normalize = !root.normalize;root.action("apply");}}
                Text {x:18px;y:114px;width:326px;height:44px;text:"Target −18 LUFS with peak protection. Changes apply when a track starts.";wrap:word-wrap;font-size:13px;color:Palette.p.ink;}
                for band[i] in ["Bass","Mid","Treble"] : Rectangle {x:18px;y:166px+i*47px;width:326px;height:38px;
                    property <int> db:i==0 ? root.low : i==1 ? root.mid : root.high;
                    Text {x:0px;width:65px;text:band;color:Palette.p.ink;vertical-alignment:center;font-size:14px;}
                    Rail {x:70px;width:182px;height:34px;fraction:(parent.db+6)/12;change(v)=>{if i==0 {root.low=round(v*12)-6;}else if i==1 {root.mid=round(v*12)-6;}else {root.high=round(v*12)-6;} }}
                    Text {x:260px;width:65px;text:parent.db+" dB";color:Palette.p.ink;horizontal-alignment:right;vertical-alignment:center;font-size:13px;}
                }
                Key {x:16px;y:315px;width:155px;height:34px;label:"Reset EQ";tap=>{root.low=0;root.mid=0;root.high=0;root.action("apply");}}
                Key {x:190px;y:315px;width:156px;height:34px;label:"Save EQ";lit:true;tap=>{root.action("apply");}}
            }
            if root.page==6 : Rectangle {
                Text {x:18px;y:55px;width:326px;height:26px;text:Palette.p.name;color:Palette.p.ink;horizontal-alignment:center;font-size:14px;font-weight:600;}
                gallery := ListView {x:14px;y:85px;width:334px;height:172px;
                    for item[i] in Palette.choices : Rectangle {height:43px;
                        Rectangle {x:2px;y:2px;width:parent.width - 6px;height:39px;border-radius:6px;background:item.base;border-width:i==root.theme ? 2px : 1px;border-color:i==root.theme ? Palette.p.ink : Palette.p.edge;
                            Rectangle {x:8px;y:9px;width:44px;height:21px;border-radius:4px;background:@linear-gradient(90deg,item.start,item.middle,item.end);border-width:1px;border-color:item.ink;}
                            Text {x:60px;width:parent.width - 82px;text:item.name;color:item.ink;vertical-alignment:center;font-size:13px;overflow:elide;}
                            if root.theme==i : Text {x:parent.width - 21px;width:18px;text:"✓";color:item.ink;vertical-alignment:center;}
                            TouchArea {mouse-cursor:pointer;clicked=>{root.theme=i;root.action("apply");}}
                        }
                    }
                }
                init=>{gallery.content-y = -43px * min(22,root.theme);}
                Text {x:16px;y:267px;height:34px;text:"Window height";color:Palette.p.ink;font-size:13px;vertical-alignment:center;}
                for size[j] in ["500","600","700"] : Key {x:125px+j*75px;y:267px;width:70px;height:34px;label:size+" px";lit:root.extra==j*100;tap=>{root.extra=j*100;root.action("apply");}}
                Text {x:16px;y:313px;height:34px;text:"Window icon";color:Palette.p.ink;font-size:13px;vertical-alignment:center;}
                for choice[k] in ["Black","Green"] : Key {x:125px+k*113px;y:313px;width:107px;height:34px;label:choice;lit:root.green-icon==(k==1);tap=>{root.green-icon=k==1;root.action("apply");}}
            }
            Text {y:357px;height:24px;color:Palette.p.ink;text:root.notice;horizontal-alignment:center;font-size:13px;}
            Text {y:389px;height:22px;color:Palette.p.secondary;text:"Muuzika 4.0.0   ·   Vibe-coded by kris";horizontal-alignment:center;font-size:12px;}
        }
    }
    }
    Rectangle {width:root.width;height:root.height;border-width:1px;border-color:black;}
}
}
