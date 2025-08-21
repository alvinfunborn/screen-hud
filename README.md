# sin5_projects_screen-hud_draft

实现一个screen-hud框架应用, 基于tauri框架, 由rust端负责按配置截屏, 截图提交给python端, python端负责处理截图获取结果, 并返回给rust端, 再由rust端发布到overlay前端, 前端负责展示

python端代码和overlay代码由rust端启动时加载到内存, 并提供接口给rust端调用

其中python端提供oninit负责环境初始化, 提供on_screenshot负责处理截图并返回结果, ondestroy负责停止
其中overlay前端提供onmessage消费rust端发送的消息(这个就是python端返回的结果), 并展示到屏幕上

功能清单
1. 加载exe同级目录下的(开发环境下加载根目录下的)plugins目录, 每个目录表示一个插件, 每个插件目录下有一个screen_hud.py和一个screen_hud.html, 其中screen_hud.py是插件的逻辑代码, screen_hud.html是插件的UI代码
2. 插件的逻辑代码需要实现oninit, on_screenshot, ondestroy三个方法, 其中oninit负责环境初始化, on_screenshot负责处理截图并返回结果, ondestroy负责停止插件; 还需要实现is_ready方法, 用于判断插件是否就绪
1. 插件的ui代码需要实现onmessage, 消费rust端emit的消息, 这个消息就是on_screenshot返回的结果
1. 主窗口启动后按tab展示已加载的插件, 每个tab页面下仍然是显示器布局
1. hud线程的启停: 每种hud的每个屏幕都可以独立启停
1. 在启动hud时要先为插件初始化环境, 即调用oninit方法, 然后检查is_ready直到返回成功