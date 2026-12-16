package {
public class LintProto {
    public function m(d:Date):void {
        trace(String.prototype);
        trace(d.customProp);
        d.customProp = 1;
    }
}
}
