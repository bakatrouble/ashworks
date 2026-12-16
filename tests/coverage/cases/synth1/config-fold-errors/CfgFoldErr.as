package {
    config namespace CFG;
    CFG var V1:int = 1;
    CFG const V2:int;
    var someGlobal:int = 5;
    CFG const V3:int = someGlobal;
    CFG const V4:int = 1;
    CFG const V4:int = 2;
    CFG const V5:int = CFG::NOPE + 1;
public class CfgFoldErr {
    public function run():int { return CFG::V4; }
}
}
