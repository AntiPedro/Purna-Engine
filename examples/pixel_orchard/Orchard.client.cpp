#include <Purna.hpp>
#include <algorithm>

static purna::Canvas2D screen(320,180);
static Instance chime;
static float x=30, y=136, speedY=0, clockTime=0;
static int fruit=0;
static constexpr int total=7;

void Start(){
    chime=Instance::New("Sound",purna::workspace());
    chime.Set("SoundId","coin.wav");
}

void Update(float dt){
    using namespace purna;
    clockTime+=dt;
    const bool action=WasKeyPressed("E") || WasKeyPressed("Space");
    const int walk=int(IsKeyDown("Right") || IsKeyDown("D"))-int(IsKeyDown("Left") || IsKeyDown("A"));
    if(fruit==total){
        if(action){fruit=0; x=30; y=136; speedY=0;}
    }else{
        x=std::clamp(x+walk*94.f*dt,0.f,944.f);
        if(action && y>=136) speedY=-198;
        speedY+=445*dt;
        y+=speedY*dt;
        if(y>=136){y=136;speedY=0;}
        if(std::abs(x-(90+fruit*127))<13 && y<119 && y>83){
            ++fruit;
            chime.Call("Play");
            screen.shake(2,0.12f);
        }
    }
    const int scroll=int(std::clamp(x-125.f,0.f,640.f));
    screen.follow(scroll+160,90);
    screen.begin(dt,0x182440);
    for(int i=0;i<50;i++)
        screen.drawRect(scroll+(i*71-scroll/5+640)%320,22+i*37%75,1,1,0x91bfea);
    for(int i=0;i<25;i++){
        int top=88+i*43%39;
        screen.drawRect(scroll+i*25-scroll/3,top,26,152-top,0x23395a);
    }
    screen.drawTilemap("orchard.csv","orchard.png",8);
    for(int i=fruit;i<total;i++)
        screen.drawSprite("orchard.png",90+i*127,102+int(2*std::sin(clockTime*4+i)),16,16,48,0,8,8);
    int frame=walk ? int(clockTime*9)%2 : 0;
    screen.drawSprite("orchard.png",int(x),int(y),16,16,32+frame*8,0,8,8);
    screen.drawText("BAHÇE   "+std::to_string(fruit)+" / 7",8,5,0xffdd91);
    screen.drawText("Yürü: A D    Zıpla: E",181,5,0x93f4e0);
    if(fruit==total){
        screen.drawRect(scroll+44,53,232,49,0x12182d);
        screen.drawText("Bahçe tamamlandı!",58,59,0xffdd91,2);
        screen.drawText("Tekrar oyna: E",118,84);
    }
    screen.present();
}
