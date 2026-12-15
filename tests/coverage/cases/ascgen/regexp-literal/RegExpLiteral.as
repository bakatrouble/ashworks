package {
public class RegExpLiteral {
    public var a:RegExp = /abc/gi;
    public var b:RegExp = /a\/b/gim;
    public var c:RegExp = /[a-z]+\d*/s;
    public var d:RegExp = new RegExp("x+y", "g");
    public function run():void { trace(a.source, b.exec("a/b"), c.test("abc12"), d.lastIndex); }
}
}
