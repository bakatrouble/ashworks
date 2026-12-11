package skins
{
import mx.core.UIComponent;
import mx.core.EdgeMetrics;
import mx.core.IBorder;
import mx.core.IFlexAsset;
import mx.core.IFlexDisplayObject;
import mx.utils.NameUtil;

[ExcludeClass]
public class BorderSkin extends mx.core.UIComponent
    implements IBorder, IFlexAsset, IFlexDisplayObject
{
    public function BorderSkin()
    {
        super();

    }

    public function get borderMetrics():EdgeMetrics
    {
        if (scale9Grid == null)
        {
            return EdgeMetrics.EMPTY;
        }
        else
        {
            return new EdgeMetrics(scale9Grid.left,
                                   scale9Grid.top,
                                   Math.ceil(measuredWidth - scale9Grid.right),
                                   Math.ceil(measuredHeight - scale9Grid.bottom));
        }
    }

}
}
