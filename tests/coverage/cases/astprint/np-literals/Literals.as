package {
  public class Literals {
    public function Literals() {}
    public function vals():* {
      var s:String = "a\tb\u0041\x41\n";
      var n:Number = 0xFF + 1e10 + .5 + NaN + Infinity;
      var re:RegExp = /ab+c[0-9]{2,3}/gi;
      var xml:XML = <root id="1"><child>{s}</child><x>{n}</x></root>;
      var attr:String = xml.@id;
      var desc:* = xml..child;
      var q:* = xml.child.(@id == 1);
      /* block comment */
      // line comment
      return [s, n, re, xml, attr, desc, q];
    }
  }
}
