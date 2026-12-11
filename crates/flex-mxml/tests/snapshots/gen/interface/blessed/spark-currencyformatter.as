package 
{
import flash.accessibility.*;
import flash.debugger.*;
import flash.display.*;
import flash.errors.*;
import flash.events.*;
import flash.external.*;
import flash.geom.*;
import flash.media.*;
import flash.net.*;
import flash.printing.*;
import flash.profiler.*;
import flash.system.*;
import flash.text.*;
import flash.ui.*;
import flash.utils.*;
import flash.xml.*;
import mx.binding.*;
import mx.core.ClassFactory;
import mx.core.DeferredInstanceFromClass;
import mx.core.DeferredInstanceFromFunction;
import mx.core.IDeferredInstance;
import mx.core.IFactory;
import mx.core.IFlexModuleFactory;
import mx.core.IPropertyChangeNotifier;
import mx.core.mx_internal;
import mx.filters.*;
import mx.styles.*;
import spark.components.Group;
import spark.components.Group;
import spark.formatters.CurrencyFormatter;
import spark.formatters.CurrencyFormatter;
import spark.formatters.CurrencyFormatter;
import spark.formatters.CurrencyFormatter;
import spark.formatters.CurrencyFormatter;
import spark.components.Label;
import spark.components.Label;
import spark.components.Group;

public class CurrencyFormatterTests extends spark.components.Group
{
	public function CurrencyFormatterTests() {}


	[Bindable]
	public var cfFormatterNoLocaleInline : spark.formatters.CurrencyFormatter;
	[Bindable]
	public var cfFormatter : spark.formatters.CurrencyFormatter;
	[Bindable]
	public var cfFormatterDecimalSeparator : spark.formatters.CurrencyFormatter;
	[Bindable]
	public var cfFormatterDigitsType : spark.formatters.CurrencyFormatter;
	[Bindable]
	public var cfFormatterFractionalDigits : spark.formatters.CurrencyFormatter;
	[Bindable]
	public var cfLabel : spark.components.Label;
	[Bindable]
	public var getLocale : spark.components.Label;

	mx_internal var _bindings : Array;
	mx_internal var _watchers : Array;
	mx_internal var _bindingsByDestination : Object;
	mx_internal var _bindingsBeginWithWord : Object;

include "CurrencyFormatterTests.mxml:0,0";

}}
