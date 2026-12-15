import flex2.compiler.util.MxmlCommentUtil;

/** Drive MxmlCommentUtil.commentToXmlComment across every branch. */
public class MxmlCommentProbe {
    public static void main(String[] args) {
        String[] comments = {
            "",
            "plain description",
            " * copied from AS\n * second line",
            "\t* starred\tline\r\n  * next",
            "@see flash.display.Sprite",
            "desc @param x the x value @return y value",
            "@",
            "@@",
            "@copy @inheritDoc",
            "head @see A @see B @copy C tail",
            "@see\tFoo\nbar",
            "prefix @tag  spaced\tcontent\nmore",
            "text @tag ]]> raw & <xml> @last",
            "  * @private no doc",
            "@mxmlc @langversion 3.0 @playerversion Flash 10",
            "only@one",
            "@space   ",
            "already<description><![CDATA[x]]></description>"
        };
        for (String c : comments) {
            System.out.println(MxmlCommentUtil.commentToXmlComment(c));
        }
    }
}
