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
import spark.formatters.NumberFormatter;
import spark.formatters.NumberFormatter;
import spark.formatters.NumberFormatter;
import spark.formatters.NumberFormatter;
import spark.formatters.NumberFormatter;
import spark.components.Label;
import spark.components.Label;

public class NumberFormatterTests extends spark.components.Group
{
	public function NumberFormatterTests() {}


	[Bindable]
	public var nfFormatterNoLocaleInline : spark.formatters.NumberFormatter;
	[Bindable]
	public var nfFormatter : spark.formatters.NumberFormatter;
	[Bindable]
	public var nfFormatterDecimalSeparator : spark.formatters.NumberFormatter;
	[Bindable]
	public var nfFormatterDigitsType : spark.formatters.NumberFormatter;
	[Bindable]
	public var nfFormatterFractionalDigits : spark.formatters.NumberFormatter;
	[Bindable]
	public var nfLabel : spark.components.Label;
	[Bindable]
	public var getLocale : spark.components.Label;

	mx_internal var _bindings : Array;
	mx_internal var _watchers : Array;
	mx_internal var _bindingsByDestination : Object;
	mx_internal var _bindingsBeginWithWord : Object;

include "NumberFormatterTests.mxml:0,0";

}}
