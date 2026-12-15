package {
class DupName { public var v:int; }
class DupName { public var w:int; }
public class FlowDupClass {
    public function FlowDupClass():void { var d:DupName = new DupName(); trace(d.v); }
}
}
