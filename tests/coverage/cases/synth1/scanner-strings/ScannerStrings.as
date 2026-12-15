package {
public class ScannerStrings {
    public function a():String { return "abc\
def"; }
    public function b():String { return 'single \'quote\' and "double"'; }
    public function c():String { return "esc\x41\u0042\n\t"; }
    public function d():String { return 'bad
string'; }
}
}
