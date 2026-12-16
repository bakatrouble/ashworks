package {
public class FlowQualified extends QBase {
    public function m():void {
        trace(public::pv, protected::tv, internal::iv);
        trace(this.public::pv, this.protected::tv);
    }
    public function bad():void {
        trace(private::rv);
        trace(nosuchns::pv);
    }
}
}
