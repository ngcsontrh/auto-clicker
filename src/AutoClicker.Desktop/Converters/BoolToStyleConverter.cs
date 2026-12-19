using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Data;

namespace AutoClicker.Desktop.Converters;

public sealed partial class BoolToStyleConverter : IValueConverter
{
    public Style? TrueStyle { get; set; }

    public Style? FalseStyle { get; set; }

    public object? Convert(object value, Type targetType, object parameter, string language) =>
        value is true ? TrueStyle : FalseStyle;

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}
