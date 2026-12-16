package util
{
    import flash.utils.Dictionary;
    import flash.utils.getQualifiedClassName;
    import flash.utils.getDefinitionByName;
    import flash.utils.describeType;
    import util.utilns;

    use namespace utilns;

    [Bindable]
    public class LangTorture implements IProcessable
    {
        public static const VERSION:String = "1.0";
        public static var counter:int = 0;
        private static var initialized:Boolean = false;

        private var _name:String;
        private var _data:Dictionary;
        public var items:Vector.<String>;
        public var numbers:Vector.<int>;

        {
            counter = 41;
            counter++;
            initialized = true;
        }

        public function LangTorture(name:String = "default", ...rest)
        {
            _name = name;
            _data = new Dictionary(true);
            items = new <String>["a", "b", "c"];
            numbers = Vector.<int>([1, 2, 3, 4, 5]);
            for each (var r:* in rest)
            {
                _data[r] = r;
            }
        }

        public function get name():String { return _name; }
        public function set name(v:String):void { _name = v; }

        utilns function internalHelper():String { return "internal"; }

        public function process(value:Object):Object
        {
            var result:Object = null;
            try
            {
                result = switchIt(int(value));
            }
            catch (e:TypeError)
            {
                result = e.message;
            }
            catch (e:Error)
            {
                throw e;
            }
            finally
            {
                counter++;
            }
            return result;
        }

        public function switchIt(n:int):String
        {
            var out:String = "";
            switch (n)
            {
                case 0: out = "zero"; break;
                case 1: out = "one"; break;
                case 2: out = "two"; break;
                case 3: out = "three"; break;
                case 4: out = "four"; break;
                case 5: out = "five"; break;
                case 6: out = "six"; break;
                case 7: out = "seven"; break;
                case 8: out = "eight"; break;
                case 9: out = "nine"; break;
                default: out = "many"; break;
            }
            switch (String(n))
            {
                case "1": out += "-s1"; break;
                case "2": out += "-s2"; break;
                default: out += "-sx";
            }
            switch (n)
            {
                case 100: out += "-sparse"; break;
                case 1000000: out += "-far"; break;
            }
            return out;
        }

        public function loops():int
        {
            var total:int = 0;
            var i:int;
            for (i = 0; i < numbers.length; i++)
            {
                if (numbers[i] % 2 == 0) continue;
                total += numbers[i];
            }
            for (var k:String in _data)
            {
                total += int(k.length);
            }
            for each (var s:String in items)
            {
                total += s.length;
            }
            var j:int = 0;
            while (j < 3) { total += ++j; }
            var d:int = 0;
            do { total += d--; } while (d > -3);
            outer: for (i = 0; i < 3; i++)
            {
                for (j = 0; j < 3; j++)
                {
                    if (j == 1) continue outer;
                    if (i == 2) break outer;
                    total++;
                }
            }
            return total;
        }

        public function regexWork(text:String):Array
        {
            var re:RegExp = /[a-z]+/gi;
            var all:Array = [];
            var m:Object;
            while ((m = re.exec(text)) != null)
            {
                all.push(m[0]);
                if (re.lastIndex > 1000) break;
            }
            var re2:RegExp = new RegExp("\\d+", "g");
            var replaced:String = text.replace(re2, "#");
            var matched:Array = text.match(/(\w+)=(\w+)/);
            var parts:Array = text.split(/[,;]/);
            var t:Boolean = /test/.test(text);
            return [all, replaced, matched, parts, t];
        }

        public function e4xWork():String
        {
            var xml:XML =
                <root>
                    <item id="1"><name>alpha</name></item>
                    <item id="2"><name>beta</name></item>
                    <item id="3"><name>gamma</name></item>
                </root>;
            var list:XMLList = xml.item;
            var filtered:XMLList = list.(@id > "1");
            var names:XMLList = xml..name;
            var first:XML = list[0];
            var attr:String = first.@id;
            var children:XMLList = first.children();
            var elems:XMLList = xml.elements("item");
            var attrs:XMLList = xml.attributes();
            var desc:XMLList = xml.descendants("name");
            var txt:XMLList = xml.text();
            var simple:Boolean = first.hasSimpleContent();
            var local:String = first.localName();
            var q:QName = new QName("", "item");
            var ns:Namespace = new Namespace("x", "urn:test");
            var qn:QName = new QName(ns, "tag");
            xml.addNamespace(ns);
            var copy:XML = first.copy();
            copy.setChildren("changed");
            var nsxml:XML = <x:tag xmlns:x="urn:test">value</x:tag>;
            var str:String = xml.toXMLString();
            var val:String = first.toString();
            var isXml:Boolean = first is XML;
            var asXml:XML = first as XML;
            delete xml.item[2];
            return str + attr + names.length() + filtered.length() + children.length()
                + elems.length() + attrs.length() + desc.length() + txt.length()
                + simple + local + q.toString() + qn.toString() + copy.toString()
                + nsxml.toString() + val + isXml + (asXml != null);
        }

        public function typeWork(o:Object):String
        {
            var s:String = "";
            s += (o is LangTorture) + "|";
            s += (o is IProcessable) + "|";
            s += (o as LangTorture) + "|";
            s += typeof(o) + "|";
            s += getQualifiedClassName(o) + "|";
            s += describeType(o).toXMLString().length + "|";
            try { getDefinitionByName("NoSuchClass"); }
            catch (e:Error) { s += "reflection-error"; }
            with (o)
            {
                s += "|with:" + String(name);
            }
            return s;
        }

        CONFIG::DEBUG
        public function debugOnly():String { return "debug"; }

        CONFIG::RELEASE
        public function releaseOnly():String { return "release"; }

        public function callStyles():String
        {
            var f:Function = function(a:int, b:int = 2):int { return a + b; };
            var applied:int = f.apply(null, [1, 2]);
            var called:int = f.call(null, 3, 4);
            var nested:Function = function():String { return "nested"; };
            var lambda:Function = function(x:int):int { return x * x; };
            var bit:int = (numbers[0] << 2) | (numbers[1] >>> 1) ^ (numbers[2] & 0xff);
            var tern:String = bit > 5 ? "big" : "small";
            var inc:int = ++counter;
            var dec:int = counter--;
            var compound:int = numbers[0];
            compound += 10; compound -= 2; compound *= 3; compound /= 2; compound %= 7;
            var voided:* = void(0);
            var del:Boolean = delete _data["x"];
            var inn:Boolean = "length" in items;
            return String(applied + called) + nested() + lambda(3) + tern
                + inc + dec + compound + voided + del + inn;
        }
    }
}
