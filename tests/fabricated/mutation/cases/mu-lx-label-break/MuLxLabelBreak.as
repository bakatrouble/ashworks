package {
public class MuLxLabelBreak {
    public function run():String {
        lbl: for (;;) { break lbl; }
        return "ok";
    }
}
}
