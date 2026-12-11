package com.beta {
  import com.acme.Foo;
  public class Baz {
    public var foo:Foo;
    public function Baz() { foo = new Foo(); }
    public function greet(s:String):String { return foo.hello(s) + "!"; }
  }
}
