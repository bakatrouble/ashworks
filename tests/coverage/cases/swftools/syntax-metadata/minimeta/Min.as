package minimeta {
    [ResourceBundle("strings")]
    public class Min {
        [ArrayElementType("int")]
        public var nums:Array;
        [InstanceType("ArrayCollection")]
        public var coll:*;
        [PercentProxy("percent")]
        public var p:Number;
        public var part:*;
    }
}
