package spark.collections {
    public class Edge {
        public var table:Vector.<Vector.<int>>;
        public var rx:RegExp = /<s:(\w+)[^>]*>/g;
        public function f(xml:XML):XMLList {
            return xml..*.(attribute("id") == "g0");
        }
    }
}
