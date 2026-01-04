# AI OS 对话状态机 - 全面测试计划

> 版本: 1.0  
> 日期: 2026-01-04

## 测试目标

验证 FSM 系统的完整功能，包括：
1. 意图分类准确性
2. 澄清策略正确性
3. Flow 状态管理
4. Effects 执行与回滚
5. Trace 可观测性
6. HTTP API 可用性
7. 前后端集成

---

## 一、编译验证测试

### 1.1 Rust 后端编译

```bash
cd src-tauri
cargo build 2>&1
```

**预期结果**: 编译成功，无错误

**检查项**:
- [ ] 所有新模块正确导出
- [ ] 依赖正确引入
- [ ] 类型定义无冲突

### 1.2 前端编译

```bash
npm run build
```

**预期结果**: 构建成功

**检查项**:
- [ ] TypeScript 类型检查通过
- [ ] Vue 组件正确编译
- [ ] 无未使用的导入警告

---

## 二、单元测试

### 2.1 Intent V2 模块测试

**文件**: `src-tauri/src/intent_v2/classifier.rs`

| 测试用例 | 输入 | 预期输出 |
|---------|------|---------|
| 明确任务创建 | "创建任务：跑步" | domain=task, action=create, confidence>0.8 |
| 模糊输入 | "一会跑步" | needs_disambiguation=true |
| 查询类 | "我有什么任务" | domain=task, action=list, confidence>0.9 |
| 闲聊类 | "你好" | domain=chat |
| 多意图 | "搜索会议并创建任务" | needs_disambiguation=true (多意图冲突) |

### 2.2 槽位提取测试

**文件**: `src-tauri/src/intent_v2/slot_extractor.rs`

| 测试用例 | 输入 | 预期槽位 |
|---------|------|---------|
| 完整任务 | "明天下午3点跑步" | time="明天下午3点", title="跑步" |
| 部分槽位 | "记录一个想法" | content=null (待提取) |
| 时间解析 | "一会" | time_raw="一会", time_parsed=null (模糊) |

### 2.3 澄清策略测试

**文件**: `src-tauri/src/disambiguator/strategy.rs`

| 测试用例 | 条件 | 预期决策 |
|---------|------|---------|
| 低置信度 | confidence=0.6, action=create | NeedsClarification |
| 高置信度只读 | confidence=0.9, action=list | AllowDirect |
| 缺少关键槽位 | action=create, title=null | NeedsClarification |
| 多意图冲突 | 2个候选意图 | NeedsClarification |

### 2.4 Flow 管理测试

**文件**: `src-tauri/src/flow/manager.rs`

| 测试用例 | 操作 | 预期结果 |
|---------|------|---------|
| 创建 Flow | start_flow("create_task") | flow_id 非空, status=Active |
| 提交槽位 | submit_slot("title", "跑步") | slots 更新 |
| 取消 Flow | cancel() | status=Cancelled |
| 回退一步 | step_back() | current_step - 1 |
| 过期处理 | 等待 TTL 超时 | status=Expired |

### 2.5 Effects 测试

**文件**: `src-tauri/src/effects/manager.rs`

| 测试用例 | 操作 | 预期结果 |
|---------|------|---------|
| 创建任务 | effect_type=Create, target=Task | 任务写入 DB |
| 回滚创建 | rollback(effect_id) | 任务从 DB 删除 |
| 更新记录 | effect_type=Update, target=Entry | 记录更新 |
| 批量执行 | execute_batch([...]) | 原子执行 |

### 2.6 Trace 测试

**文件**: `src-tauri/src/trace/logger.rs`

| 测试用例 | 操作 | 预期结果 |
|---------|------|---------|
| 开始 Trace | start_trace(session_id) | trace_id 非空 |
| 记录事件 | record_intent_classified(...) | events 增加 |
| 结束 Trace | finish_trace() | end_time 非空 |
| 查询 Trace | get_session_traces(session_id) | 返回 Trace 列表 |

---

## 三、集成测试

### 3.1 核心场景: "一会跑步"

```
输入: "一会跑步"

流程:
1. IntentClassifierV2 分类
   - domain: task
   - action: create (或 note.create)
   - confidence: 0.65 (低于阈值)
   - needs_disambiguation: true

2. DisambiguationStrategy 决策
   - 触发原因: 低置信度 + 时间模糊 + 意图不明确
   - 生成澄清问题

3. QuestionGenerator 生成问题
   - "要把'跑步'创建成任务吗？默认设为今天 21:00。"
   - 选项: ["创建任务", "仅记录", "不用"]

4. 用户回复: "创建"

5. ResponseParser 解析
   - 选择: 创建任务
   - 继续收集槽位

6. FlowManager
   - 创建 create_task flow
   - 槽位: {title: "跑步", time: "21:00"}

7. EffectManager 执行
   - 创建任务到 DB
   - 记录审计日志

8. 返回确认消息
   - "已创建任务：跑步（21:00）"
```

**验证点**:
- [ ] 意图分类触发澄清
- [ ] 澄清问题自然流畅
- [ ] 用户回复正确解析
- [ ] Flow 正确管理状态
- [ ] 任务成功创建
- [ ] Trace 完整记录

### 3.2 高风险操作确认

```
输入: "删除所有已完成的任务"

流程:
1. 意图分类: domain=task, action=delete_batch
2. ConfirmationPolicy: risk_level=high
3. 生成确认请求
4. 用户确认后执行
```

**验证点**:
- [ ] 高风险操作触发确认
- [ ] 确认信息包含变更摘要
- [ ] 取消后不执行
- [ ] 确认后正确执行

### 3.3 Flow 中断与恢复

```
场景: 创建任务过程中用户说"算了"

流程:
1. 开始创建任务 Flow
2. 收集到部分槽位
3. 用户输入: "算了"
4. cancel() 取消 Flow
5. 返回 Idle 状态
```

**验证点**:
- [ ] "算了" 正确识别为取消指令
- [ ] Flow 状态变为 Cancelled
- [ ] 无 Effect 执行
- [ ] 返回友好提示

### 3.4 多轮槽位收集

```
场景: 创建提醒，需要多轮对话

对话:
User: "提醒我"
Bot: "提醒你什么？"
User: "明天开会"
Bot: "什么时间提醒？"
User: "早上9点"
Bot: "已创建提醒：明天开会（9:00）"
```

**验证点**:
- [ ] 缺失槽位正确识别
- [ ] 每轮只问一个问题
- [ ] 槽位正确累积
- [ ] 最终执行正确

---

## 四、HTTP API 测试

### 4.1 意图分类 API

```http
POST /api/fsm/intent/classify
Content-Type: application/json

{
  "sessionId": "test-session-1",
  "input": "一会跑步"
}
```

**预期响应**:
```json
{
  "success": true,
  "result": {
    "domain": "task",
    "action": "create",
    "confidence": 0.65,
    "needsDisambiguation": true
  },
  "needsDisambiguation": true,
  "clarification": {
    "question": "要把'跑步'创建成任务吗？",
    "options": ["创建任务", "仅记录", "不用"]
  },
  "traceId": "xxx"
}
```

### 4.2 执行意图 API

```http
POST /api/fsm/intent/execute
Content-Type: application/json

{
  "sessionId": "test-session-1",
  "intent": {
    "domain": "task",
    "action": "create",
    "slots": {"title": "跑步", "time": "21:00"}
  },
  "confirmed": false
}
```

### 4.3 澄清回复 API

```http
POST /api/fsm/clarify
Content-Type: application/json

{
  "sessionId": "test-session-1",
  "clarificationId": "xxx",
  "response": "创建任务",
  "selectedOption": 0
}
```

### 4.4 Flow 管理 API

```http
POST /api/fsm/flow
Content-Type: application/json

{
  "sessionId": "test-session-1",
  "action": {"type": "get_current"}
}
```

### 4.5 FSM 状态查询 API

```http
GET /api/fsm/test-session-1
```

### 4.6 Trace 查询 API

```http
POST /api/fsm/traces
Content-Type: application/json

{
  "sessionId": "test-session-1",
  "limit": 10
}
```

---

## 五、前端组件测试

### 5.1 ClarificationDialog 测试

- [ ] 正确显示问题
- [ ] 选项可点击选择
- [ ] 支持自定义输入
- [ ] 确认/取消按钮工作
- [ ] 动画效果正常

### 5.2 ConfirmationDialog 测试

- [ ] 正确显示风险等级颜色
- [ ] 变更摘要正确显示
- [ ] 高风险显示警告
- [ ] 确认/取消按钮工作

### 5.3 FlowProgress 测试

- [ ] 进度条正确显示
- [ ] 已收集槽位显示
- [ ] 缺失槽位显示
- [ ] 取消/回退按钮工作
- [ ] 过期倒计时显示

### 5.4 useFsm 组合函数测试

- [ ] classifyIntent 正确调用 API
- [ ] 自动处理澄清流程
- [ ] 自动处理确认流程
- [ ] Flow 状态同步
- [ ] 错误处理正确

---

## 六、性能测试

### 6.1 意图分类延迟

| 场景 | 目标 | 测量方法 |
|-----|------|---------|
| 简单输入 | <500ms | Trace duration |
| 复杂输入 | <1000ms | Trace duration |
| LLM 调用 | <2000ms | Trace duration |

### 6.2 并发测试

- 10 个并发会话
- 每会话 5 轮对话
- 监控内存和响应时间

---

## 七、测试执行步骤

### Step 1: 编译验证

```bash
# 后端编译
cd src-tauri
cargo build

# 前端编译  
cd ..
npm run build
```

### Step 2: 运行单元测试

```bash
cd src-tauri
cargo test
```

### Step 3: 启动服务

```bash
# 启动后端
cargo run

# 启动前端 (新终端)
npm run dev
```

### Step 4: API 测试

使用 curl 或 Postman 测试各 API 端点

### Step 5: E2E 测试

在浏览器中测试完整对话流程

---

## 八、问题记录模板

| # | 模块 | 问题描述 | 严重程度 | 状态 |
|---|------|---------|---------|------|
| 1 | | | | |
| 2 | | | | |

---

## 九、测试结论

完成所有测试后，填写：

- **编译状态**: ✅ / ❌
- **单元测试**: ✅ / ❌ (X/Y 通过)
- **集成测试**: ✅ / ❌ (X/Y 通过)
- **API 测试**: ✅ / ❌ (X/Y 通过)
- **前端测试**: ✅ / ❌ (X/Y 通过)
- **整体评估**: 可发布 / 需修复 / 阻塞


