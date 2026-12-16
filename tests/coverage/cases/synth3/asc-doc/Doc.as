/**
 * Package-level documentation for the docx package.
 * @see Doc
 */
package docx {
    /** Namespace documentation. */
    public namespace myns;

    /**
     * Other helper interface docs.
     */
    internal interface OtherHelper {
        /** Other docs. */
        function other():void;
    }

    /**
     * An internal helper interface.
     * @author synth3
     */
    internal interface Helper {
        /**
         * Does helper work.
         * @param x the input value
         * @return true when it worked
         */
        function help(x:int):Boolean;
    }

    /**
     * Sub helper interface docs.
     */
    internal interface SubHelper extends Helper, OtherHelper {
    }

    /**
     * Base class documentation.
     */
    internal class Base {
    }

    /**
     * Top level function documentation.
     */
    function topLevelFn():void {
    }

    /**
     * Widget class documentation spanning multiple lines.
     * This is the long description of the widget.
     *
     * @example
     * var w:Widget = new Widget();
     *
     * @default normal
     * @throws Error when broken
     * @unknownTag whatever
     */
    /** Event documentation here. */
    [Event(name="change", type="flash.events.Event")]
    /** Style documentation here. */
    [Style(name="skinClass", type="Class", inherit="no")]
    [SkinStates("normal", "hover", "disabled")]
    public class Widget extends Base implements Helper, OtherHelper {
        /**
         * Counter of widgets.
         */
        public static var count:int = 0;

        /**
         * The widget name.
         * @default unnamed
         */
        public var name:String = "unnamed";

        /**
         * A constant number.
         */
        public const MAX:int = 42;

        /**
         * Untyped field without initializer.
         */
        public var anything;

        /**
         * Boolean flag field.
         */
        public var enabledFlag:Boolean = true;

        /**
         * Null initializer field.
         */
        public var nothing:* = null;

        /**
         * Member-expression initializer field.
         */
        public var kindName:String = Shared.KIND;

        /**
         * Dynamic member initializer field.
         */
        public var dynInit:* = Shared.someVar;

        /**
         * Array initializer field.
         */
        public var items:Array = [1, 2, 3];

        /**
         * Indexed type field.
         */
        public var scores:Vector.<int> = new Vector.<int>();

        /**
         * Nested indexed type field.
         */
        public var matrix:Vector.<Vector.<String>>;

        /**
         * Widget vector field.
         */
        public var widgets:Vector.<Widget>;

        /**
         * Non-public field.
         */
        private var secretField:String = "hidden";

        /**
         * Protected field.
         */
        protected var protField:int = 7;

        /**
         * Internal field.
         */
        internal var intField:String = "in";

        /**
         * Creates a widget.
         * @param name the widget name
         * @param size optional size multiplier
         */
        public function Widget(name:String = "w", size:int = 1) {
        }

        /**
         * Does the helping work.
         * @param x input
         * @return result
         */
        public function help(x:int):Boolean {
            return x > 0;
        }

        /**
         * Other interface method docs.
         */
        public function other():void {
        }

        /**
         * Static helper method.
         * @param label the label
         */
        public static function describe(label:String):String {
            return "W:" + label;
        }

        /**
         * Final method.
         */
        final public function lockIt():void {
        }

        /**
         * The current mode value.
         */
        public function get mode():String {
            return name;
        }

        /**
         * Sets the current mode.
         */
        public function set mode(v:String):void {
            this.name = v;
        }

        /**
         * Protected method documentation.
         * @param who who called
         */
        protected function touchWho(who:String):void {
        }

        /**
         * Private method documentation.
         */
        private function hiddenMethod():void {
        }
    }

    /**
     * Holder of shared constants.
     */
    internal class Shared {
        /**
         * A mutable static.
         */
        public static var someVar:String = "v";

        /**
         * The shared kind constant.
         */
        public static const KIND:String = "widget-kind";
    }
}
