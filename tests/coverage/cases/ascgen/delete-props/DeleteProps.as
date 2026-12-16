package {
public dynamic class DeleteProps {
    public var fixed:int = 1;
    public function run():void {
        var o:Object = {a:1,b:2};
        var arr:Array = [1,2,3];
        var x:XML = <r a="1"><c b="2"/></r>;
        delete o.a;
        delete o["b"];
        delete arr[1];
        delete x.@a;
        delete x.c.@b;
        delete this.dynamicProp;
        this.dynamicProp = 5;
        delete this.dynamicProp;
        trace(o.a, arr.length, x.@a.length());
    }
}
}
