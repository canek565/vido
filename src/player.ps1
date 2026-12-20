$ErrorActionPreference='Stop'
Add-Type -AssemblyName PresentationFramework
[xml]$xml=@"
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" Background="#10101B" Width="880" Height="560" MinWidth="480" MinHeight="290" WindowStartupLocation="CenterScreen">
<DockPanel>
<StackPanel DockPanel.Dock="Bottom" Margin="18,10,18,14">
<Slider Name="seek" Minimum="0" Maximum="1"/>
<DockPanel Margin="0,8,0,0">
<Button Name="play" Width="110" Height="32" Background="#8857EE" Foreground="White" BorderThickness="0">Пауза</Button>
<Slider DockPanel.Dock="Right" Name="audio" Width="100" Minimum="0" Maximum="1" Value="0.8" VerticalAlignment="Center"/>
<TextBlock Name="clock" Foreground="White" Margin="16,0" VerticalAlignment="Center"/>
</DockPanel></StackPanel>
<MediaElement Name="media" LoadedBehavior="Manual" Stretch="Uniform"/>
</DockPanel></Window>
"@
$w=[Windows.Markup.XamlReader]::Load((New-Object Xml.XmlNodeReader $xml))
$w.Title='Vido  ·  '+[IO.Path]::GetFileName($env:VIDO_MEDIA)
$m=$w.FindName('media')
$b=$w.FindName('play')
$s=$w.FindName('seek')
$a=$w.FindName('audio')
$c=$w.FindName('clock')
$m.Volume=0.8
$m.Source=[Uri]::new($env:VIDO_MEDIA)
$b.add_Click({if($b.Content -eq 'Пауза'){$m.Pause();$b.Content='Продолжить'}else{$m.Play();$b.Content='Пауза'}})
$m.add_MediaEnded({$m.Stop();$b.Content='Повторить'})
$m.add_MediaFailed({$c.Text='Кодек недоступен. Нажмите «Открыть» в истории.'})
$a.add_ValueChanged({$m.Volume=$a.Value})
$s.add_PreviewMouseLeftButtonUp({$m.Position=[TimeSpan]::FromSeconds($s.Value)})
$t=New-Object Windows.Threading.DispatcherTimer
$t.Interval=[TimeSpan]::FromMilliseconds(350)
$t.add_Tick({if($m.NaturalDuration.HasTimeSpan){
$s.Maximum=$m.NaturalDuration.TimeSpan.TotalSeconds
if(!$s.IsMouseCaptureWithin){$s.Value=$m.Position.TotalSeconds}
$c.Text=$m.Position.ToString('hh\:mm\:ss')+'   /   '+$m.NaturalDuration.TimeSpan.ToString('hh\:mm\:ss')
}})
$t.Start()
$m.Play()
$null=$w.ShowDialog()
$t.Stop()
$m.Close()
